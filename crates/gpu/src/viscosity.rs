//! Implicit viscosity on the GPU (ADR 0039, `shaders/viscosity.wgsl`): the CPU's backward Euler rows, solved by the
//! pressure solve's multigrid-preconditioned CG on a lattice of faces (`shaders/viscosity_mg.wgsl`, ADR 0048 stage
//! B), so the work to converge does not grow with the stiffness. Recorded apart from the substep and encoded only
//! once a viscous liquid is in the box, so thin liquids pay nothing.

use crate::kernels::{groups, Cfg, Gpu, Op};
use crate::solve::{Shared, Solver};
use crate::taken::Taken;

/// The buffers the rows read and write.
pub(crate) struct Bufs<'a> {
    pub parts: &'a wgpu::Buffer,
    pub count: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub cell: &'a wgpu::Buffer,
    pub acc: &'a wgpu::Buffer,
    pub wf: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    /// The particles' enthalpy (heat.rs), which a cooling liquid's viscosity follows.
    pub state: &'a wgpu::Buffer,
    /// Per cell, [relative density of a mixed cell | its viscosity over the reference density], the second for g2p's
    /// Stokes cap on the slip, written here after the gather.
    pub slip: &'a wgpu::Buffer,
}

/// The solver's tile, cells a side (solve.rs, tiles.wgsl).
const TILE: u32 = 16;

/// The most particles a cell's sums leave room for, as heat.rs sizes its own.
const CELL_PARTICLES: f32 = 32.0;

/// The multigrid's settings for the viscous solve: the coarsest level's cells, its sweep pairs, CG iterations.
pub(crate) struct Solve {
    pub coarsest_cells: u32,
    pub coarse_sweep_pairs: u32,
    pub iterations: u32,
}

/// The viscosity's dispatches, in two parts: the gather and the stiff faces' weights, before the projection, and the
/// solve after it (ADR 0047). For a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles; the
/// reference density `rho_ref`. `zero` clears a buffer of n words.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (taken, rho_ref): (&Taken, f32),
    (capacity, solve): (u32, Solve),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> (Vec<Op>, Vec<Op>) {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nf) = (nx * ny, (nx + 1) * ny + nx * (ny + 1));
    let w4 = |n: u32| 4 * u64::from(n);
    let vsum = gpu.storage("viscosity sums", w4(2 * nc));
    let fv = gpu.storage("viscous faces", w4(nf));
    let mut mats: Vec<[f32; 4]> = taken
        .viscosity
        .iter()
        .zip(&taken.viscosity_curve)
        .map(|(&mu, c)| c.map_or([mu, 0.0, 0.0, 0.0], |(_, hot, cold, slope)| [mu, hot, cold, slope]))
        .collect();
    // The coarse sum's scale: a cell of the densest viscous liquid at the stiffest viscosity fits in 2^30.
    let mu_max = taken.viscosity.iter().zip(&taken.viscosity_curve).map(|(&mu, c)| c.map_or(mu, |c| c.0)).fold(1.0, f32::max);
    let coarse = (1u32 << 30) as f32 / (CELL_PARTICLES * taken.viscous_ratio_max * mu_max);
    mats[0] = [taken.viscosity_min, rho_ref, coarse, 0.0];
    let mats = gpu.storage_init("viscous materials", bytemuck::cast_slice(&mats));
    let m = gpu.module("viscosity", &[include_str!("shaders/viscosity_lattice.wgsl"), include_str!("shaders/viscosity.wgsl")].concat(), 10);
    let bufs = [b.parts, b.count, b.kind, b.cell, b.acc, b.wf, b.vel, &vsum, &fv, &mats];
    let bind = gpu.bind(&m, cfg, params, &bufs);
    let mu_m = gpu.module("viscosity_mu", include_str!("shaders/viscosity_mu.wgsl"), 7);
    let mu_bind = gpu.bind(&mu_m, cfg, params, &[b.parts, b.state, &mats, &vsum, b.count, b.cell, b.slip]);
    let mut pre = vec![zero(gpu, &vsum, 2 * nc)];
    pre.push(Op { pipe: gpu.pipe(&mu_m, "gather"), bind: mu_bind, groups: groups(capacity) });
    pre.push(Op { pipe: gpu.pipe(&mu_m, "slip_mu"), bind: mu_bind, groups: groups(nc) });
    pre.push(Op { pipe: gpu.pipe(&m, "stiff"), bind, groups: groups(nf) });
    let mut ops = vec![Op { pipe: gpu.pipe(&m, "faces"), bind, groups: groups(nf) }];
    // Both components on one lattice nx + 1 wide: u in rows 0 to ny - 1, v from the first multiple of the tile at or
    // past ny (viscosity_mg.wgsl).
    let gap = ny.div_ceil(TILE) * TILE;
    let (lw, lh) = (nx + 1, gap + ny + 1);
    let (lkind, lb) = (gpu.storage("viscous lattice kind", w4(lw * lh)), gpu.storage("viscous rhs", w4(lw * lh)));
    let unused = gpu.storage("viscous unused", 16);
    let sh = Shared { params, kind: &lkind, wf: &unused, nx: lw, ny: lh, coarsest_cells: solve.coarsest_cells, coarse_sweep_pairs: solve.coarse_sweep_pairs };
    let solver = Solver::new(gpu, &sh, &[(&lb, true)]);
    let mg = gpu.module("viscosity_mg", &[include_str!("shaders/viscosity_lattice.wgsl"), include_str!("shaders/viscosity_mg.wgsl")].concat(), 10);
    let lcfg = Cfg { b: gap, n: lw * lh, ..cfg };
    let mg_bind = gpu.bind(&mg, lcfg, params, &[b.kind, b.count, b.wf, b.vel, &fv, &mats, &solver.coef, &lkind, &lb, &solver.x[0]]);
    ops.push(Op { pipe: gpu.pipe(&mg, "rows"), bind: mg_bind, groups: groups(lw * lh) });
    solver.record_coarse_levels(&mut ops);
    let _ = solver.record(&mut ops, 0, solve.iterations);
    ops.push(Op { pipe: gpu.pipe(&mg, "out"), bind: mg_bind, groups: groups(lw * lh) });
    (pre, ops)
}
