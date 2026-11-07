//! The grains' friction on the GPU (ADR 0038, `shaders/friction.wgsl`): the CPU's stress rows, swept in four colours
//! a dispatch each, with the effective stress in the bound. Recorded apart from the substep and encoded only once a
//! grain is in the box, so liquids alone pay nothing.

use crate::kernels::{Cfg, Dispatch, Gpu, Op, groups};
use jp_base::dmath::{DEG, sin};
use jp_materials::{Family, MaterialId, Table};

/// The buffers the rows read and write.
pub(crate) struct Bufs<'a> {
    pub parts: &'a wgpu::Buffer,
    pub count: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub cell: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub phi: &'a wgpu::Buffer,
}

/// Per material id as `friction.wgsl` reads it, two each: (granular, sin(phi), cohesion Pa, permeability m2), slot 0's
/// last word the reference density; then the compression line (ADR 0102), (b, 1/sigma_c, least J, 1 + e0), zero for none.
fn mats(table: &Table, rho_ref: f32, jam: [f32; 3]) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = (0..=table.len() as u16)
        .flat_map(|id| match table.get(MaterialId(id)) {
            Some(m) if m.family == Family::Granular => [
                [1.0, sin(m.friction_angle_deg * DEG), m.cohesion_pa, m.permeability_m2],
                m.compaction().map_or([0.0; 4], |l| [l.b, 1.0 / l.sigma_c, l.j_min, l.voids]),
            ],
            _ => [[0.0; 4]; 2],
        })
        .collect();
    out[0] = [0.0, 0.0, 0.0, rho_ref];
    out.push([0.0, jam[0], jam[1], jam[2]]);
    out
}

/// Per material id as `g2p.wgsl` reads it for pore flow (pixel-game-4#160): a liquid's density over its viscosity,
/// s/m2, so that k g times it is Darcy's speed; 0 for the rest. At the spawn viscosity: a cooled lava's is not followed.
pub(crate) fn fluidity(table: &Table) -> Vec<f32> {
    (0..=table.len() as u16)
        .map(|id| match table.get(MaterialId(id)) {
            Some(m) if m.family == Family::Liquid => m.density_kg_m3 / m.viscosity_pa_s,
            _ => 0.0,
        })
        .collect()
}

/// Where the bodies' mass per area starts in the friction rows, in f32s (friction.wgsl `load_at`, ADR 0105): after
/// W, u, the two bounds, the faces' 1/rho and the cell and corner laws. One f32 a cell, kg/m2, written by the host.
pub(crate) fn load_at(nx: u32, ny: u32) -> u32 {
    let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
    7 * nc + 6 * nn + nf
}

/// The rows' buffers kept for `probe` and the slip: grain sums (and the pore cells, `g2p.wgsl` `slip`), bounds and face weights, impulses, the face velocities, and the
/// position correction's face velocities once the substep sets it.
pub(crate) struct Kept {
    pub gsum: wgpu::Buffer,
    pub fr: wgpu::Buffer,
    pub acc: wgpu::Buffer,
    pub vel: wgpu::Buffer,
    pub corr: Option<wgpu::Buffer>,
}

/// How many of the ops lead: the cleared sums, `gather` .. `faces`, `begin` and `apply`. With rounds (ADR 0105 fix 3)
/// they run before the projection, the bounds from the last substep's projected pressure, so the kept stress is in what
/// the projection solves for and is not clamped to a liquid's pressure.
pub(crate) const EARLY: usize = 8;
/// Where in the ops the bounds are: `column`, `compact`, `corners`.
pub(crate) const BOUNDS: std::ops::Range<usize> = 2..5;
/// Where in the ops `faces` is.
pub(crate) const FACES: usize = 5;

/// The friction's dispatches for a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles, `sweeps`
/// sweeps of the four colours, then the jam (rate 1/s, stress Pa, speed m/s) where its rate is above 0. `zero` clears a buffer of n
/// words. Also a later round's (ADR 0105 fix 3): the sweeps again, the impulses carried
/// on; and how many ops end the list (the jam, `keep`), which go after the rounds. The first
/// [`EARLY`] ops are the gather, the bounds, the faces and the kept impulses onto the faces. Last, the kept impulses
/// split about the projection: its early share, the rest, and with `bearing_early_under` (cfg.c 1) `share`, which sets
/// the early share E where a body bears; then `foot`, `edges` and `widen`, which add the failure zones beside a footing
/// to where a body bears, out to `bearing_under_reach` (cfg.d's f32 bits) footprint widths.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (table, rho_ref): (&Table, f32),
    (capacity, sweeps, jam): (u32, u32, [f32; 3]),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> (Vec<Op>, Kept, Vec<Op>, usize, [Op; 6]) {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
    let w4 = |n: u32| 4 * u64::from(n);
    let gsum = gpu.storage("grain sums", w4(5 * nc));
    let fr = gpu.storage("friction rows", w4(load_at(nx, ny) + 3 * nc + nn + 5 * nx));
    let acc = gpu.storage("friction impulses", w4(nc + nn + 1));
    let mats = gpu.storage_init("grain materials", bytemuck::cast_slice(&mats(table, rho_ref, jam)));
    let m = gpu.module("friction", include_str!("shaders/friction.wgsl"), 10);
    let bufs = [b.parts, b.count, b.kind, b.cell, b.vel, b.phi, &gsum, &fr, &acc, &mats];
    let bind = gpu.bind(&m, cfg, params, &bufs);
    let mut ops = vec![zero(gpu, &gsum, 5 * nc)];
    for (name, n) in [("gather", capacity), ("column", nx), ("compact", capacity), ("corners", nn), ("faces", nf), ("begin", nc + nn), ("apply", nf)] {
        ops.push(Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) });
    }
    let sweep = gpu.pipe(&m, "sweep");
    let colours: Vec<Op> =
        (0..4u32).map(|a| Op { pipe: sweep, bind: gpu.bind(&m, Cfg { a, ..cfg }, params, &bufs), groups: groups(if a < 2 { nc } else { nn }) }).collect();
    for _ in 0..sweeps {
        ops.extend_from_slice(&colours);
    }
    let mut round = Vec::new();
    for _ in 0..sweeps {
        round.extend_from_slice(&colours);
    }
    let before = ops.len();
    if jam[0] > 0.0 {
        ops.push(Op { pipe: gpu.pipe(&m, "jam"), bind, groups: groups(nc) });
    }
    ops.push(Op { pipe: gpu.pipe(&m, "keep"), bind, groups: Dispatch::Direct([1, 1]) });
    let tail = ops.len() - before;
    let apply = gpu.pipe(&m, "apply");
    let [early, rest] = [1, 2].map(|b| Op { pipe: apply, bind: gpu.bind(&m, Cfg { b, ..cfg }, params, &bufs), groups: groups(nf) });
    let share = Op { pipe: gpu.pipe(&m, "share"), bind, groups: groups(nc + nn) };
    let [foot, edges, widen] = [("foot", nx), ("edges", nx), ("widen", nc)].map(|(name, n)| Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) });
    (ops, Kept { gsum, fr, acc, vel: b.vel.clone(), corr: None }, round, tail, [early, rest, share, foot, edges, widen])
}
