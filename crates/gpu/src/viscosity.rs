//! Implicit viscosity on the GPU (ADR 0039, `shaders/viscosity.wgsl`): the CPU's backward Euler rows, red-black
//! Gauss-Seidel a colour a dispatch. Recorded apart from the substep and encoded only once a viscous liquid is in the
//! box, so thin liquids pay nothing.

use crate::kernels::{Cfg, Gpu, Op, groups};
use crate::taken::Taken;

/// The buffers the rows read and write.
pub(crate) struct Bufs<'a> {
    pub parts: &'a wgpu::Buffer,
    /// The terrain words a cell, for whose wall a face is (visc_wall.wgsl).
    pub solid: &'a wgpu::Buffer,
    pub count: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub cell: &'a wgpu::Buffer,
    pub acc: &'a wgpu::Buffer,
    pub wf: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    /// Which faces a particle reached in the scatter, for the shear rate (ADR 0077).
    pub valid: &'a wgpu::Buffer,
    /// The particles' enthalpy (heat.rs), which a cooling liquid's viscosity follows.
    pub state: &'a wgpu::Buffer,
    /// Per cell, [relative density of a mixed cell | its viscosity over the reference density], the second for g2p's
    /// Stokes cap on the slip, written here after the gather.
    pub slip: &'a wgpu::Buffer,
}

/// The most particles a cell's sums leave room for, as heat.rs sizes its own.
const CELL_PARTICLES: f32 = 32.0;

/// The ledger's probe of the sweeps (pixel-game-4#161): `residual` writes each solved face's residual into the third
/// part of `fv`, [viscosity | velocity before the solve | residual] a face. Never in the substep.
pub(crate) struct Probe {
    pub residual: Op,
    pub fv: wgpu::Buffer,
}

/// The viscosity's dispatches, in two parts: the gather and the stiff faces' weights, before the projection, and the
/// sweeps after it (ADR 0047); and the ledger's probe. For a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles, `sweeps`
/// red-black sweeps; the reference density `rho_ref`. `zero` clears a buffer of n words.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (taken, rho_ref): (&Taken, f32),
    (capacity, sweeps): (u32, u32),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> (Vec<Op>, Vec<Op>, Probe) {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nf) = (nx * ny, (nx + 1) * ny + nx * (ny + 1));
    let w4 = |n: u32| 4 * u64::from(n);
    let vsum = gpu.storage("viscosity sums", w4(2 * nc));
    // A row a body after the faces' three parts (visc_wall.wgsl `body_row`).
    let fv = gpu.storage("viscous faces", w4(3 * nf + 16 * crate::MAX_BODIES as u32));
    let mut mats: Vec<[f32; 4]> = taken
        .viscosity
        .iter()
        .zip(&taken.viscosity_curve)
        .map(|(&mu, c)| c.map_or([mu, 0.0, 0.0, 0.0], |(_, hot, cold, slope)| [mu, hot, cold, slope]))
        .collect();
    // The coarse sum's scale: a cell of the densest viscous liquid at the stiffest viscosity fits in 2^30, sheared
    // included (ADR 0077).
    let stiffest = |(&mu, c): (&f32, &Option<(f32, f32, f32, f32)>)| c.map_or(mu, |c| c.0);
    let rates = taken.viscosity.iter().zip(&taken.viscosity_rate).map(|(&mu, r)| mu * (1.0 + r[0].max(0.0)));
    let mu_max = taken.viscosity.iter().zip(&taken.viscosity_curve).map(stiffest).chain(rates).fold(1.0, f32::max);
    let coarse = (1u32 << 30) as f32 / (CELL_PARTICLES * taken.viscous_ratio_max * mu_max);
    mats[0] = [taken.viscosity_min, rho_ref, coarse, 0.0];
    // The shear-rate rows after the curves, one per id (viscosity_mu.wgsl reads the second half).
    mats.extend_from_slice(&taken.viscosity_rate);
    let mats = gpu.storage_init("viscous materials", bytemuck::cast_slice(&mats));
    let m = gpu.module("viscosity", concat!(include_str!("shaders/visc_wall.wgsl"), include_str!("shaders/viscosity.wgsl")), 10);
    let bufs = [b.solid, b.count, b.kind, b.cell, b.acc, b.wf, b.vel, &vsum, &fv, &mats];
    let bind = gpu.bind(&m, cfg, params, &bufs);
    let mu_m = gpu.module("viscosity_mu", include_str!("shaders/viscosity_mu.wgsl"), 9);
    let mu_bind = gpu.bind(&mu_m, cfg, params, &[b.parts, b.state, &mats, &vsum, b.count, b.cell, b.slip, b.vel, b.valid]);
    let mut pre = vec![zero(gpu, &vsum, 2 * nc)];
    pre.push(Op { pipe: gpu.pipe(&mu_m, "gather"), bind: mu_bind, groups: groups(capacity) });
    pre.push(Op { pipe: gpu.pipe(&mu_m, "slip_mu"), bind: mu_bind, groups: groups(nc) });
    pre.push(Op { pipe: gpu.pipe(&m, "stiff"), bind, groups: groups(nf) });
    let mut ops = vec![Op { pipe: gpu.pipe(&m, "faces"), bind, groups: groups(nf) }];
    let sweep = gpu.pipe(&m, "sweep");
    let colours: Vec<Op> = (0..2u32).map(|a| Op { pipe: sweep, bind: gpu.bind(&m, Cfg { a, ..cfg }, params, &bufs), groups: groups(nf) }).collect();
    for _ in 0..sweeps {
        ops.extend_from_slice(&colours);
    }
    let residual = Op { pipe: gpu.pipe(&m, "residual"), bind, groups: groups(nf) };
    (pre, ops, Probe { residual, fv })
}
