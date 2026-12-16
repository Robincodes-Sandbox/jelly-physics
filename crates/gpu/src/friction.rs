//! The grains' friction on the GPU (ADR 0038, `shaders/friction.wgsl`): the CPU's stress rows, swept in four colours
//! a dispatch each, with the effective stress in the bound. Recorded apart from the substep and encoded only once a
//! grain is in the box, so liquids alone pay nothing.

use crate::kernels::{Cfg, Gpu, Op, groups};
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

/// Per material id as `friction.wgsl` reads it, two each: (signed dry density ratio, sin(phi), cohesion Pa, permeability m2), slot 0's
/// last word the reference density; then the compression line (ADR 0102), (b, 1/sigma_c, least J, 1 + e0), zero for none.
fn mats(table: &Table, rho_ref: f32, jam: [f32; 3]) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = (0..=table.len() as u16)
        .flat_map(|id| match table.get(MaterialId(id)) {
            Some(m) if m.family == Family::Granular => [
                [
                    if m.cohesion_pa == 0.0 || m.dry_powder { m.density_kg_m3 / rho_ref } else { -m.density_kg_m3 / rho_ref },
                    sin(m.friction_angle_deg * DEG),
                    m.cohesion_pa,
                    m.permeability_m2,
                ],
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

/// Where the bodies' mass per area starts in the friction rows, in f32s (friction.wgsl `load_at`, ADR 0119): after
/// W, u, the two bounds, the faces' 1/rho and the cell and corner laws. One f32 a cell, kg/m2, written by the host
/// (ground.rs); then one a cell, 1 where `column` carries a body's weight through it (lock.wgsl reads it).
pub(crate) fn load_at(nx: u32, ny: u32) -> u32 {
    let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
    7 * nc + 6 * nn + nf
}

/// Where the bodies' region starts in the friction rows (grip_layout.wgsl, ADR 0121): after the bodies' load and the
/// column's marks. Per face a word, then per body eight and six.
pub(crate) fn grip_at(nx: u32, ny: u32) -> u32 {
    load_at(nx, ny) + 2 * nx * ny
}
/// Words a body has in the friction rows past the faces' (its record and two copies of its folded sums) and in the
/// grain sums (two copies of a colour's sums and its face count).
const GRIP_ROW_WORDS: u32 = 8 + 6;
const GRIP_SUM_WORDS: u32 = 7;
/// The friction's shader with the bodies' parts (ADR 0121).
pub(crate) const SHADER: &str = concat!(
    include_str!("shaders/friction.wgsl"),
    include_str!("shaders/friction_active.wgsl"),
    include_str!("shaders/grip_layout.wgsl"),
    include_str!("shaders/friction_grip.wgsl")
);
/// The friction's shader without them, for the list that runs with `matter.body_friction` off.
const SHADER_OFF: &str =
    concat!(include_str!("shaders/friction.wgsl"), include_str!("shaders/friction_active.wgsl"), include_str!("shaders/friction_grip_off.wgsl"));

/// The rows' buffers kept for `probe` and the slip: grain sums (and the pore cells, `g2p.wgsl` `slip`), bounds and face weights, impulses, the face velocities, and the
/// position correction's face velocities once the substep sets it.
pub(crate) struct Kept {
    #[cfg(not(target_arch = "wasm32"))]
    pub cell: wgpu::Buffer,
    pub gsum: wgpu::Buffer,
    pub fr: wgpu::Buffer,
    pub acc: wgpu::Buffer,
    pub vel: wgpu::Buffer,
    pub corr: Option<wgpu::Buffer>,
}

/// The friction's dispatches for a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles, `sweeps`
/// sweeps of the four colours, then the jam (rate 1/s, stress Pa, speed m/s) where its rate is above 0. `zero` clears a buffer of n
/// words. The second list is the same friction with walls that move (ADR 0121), dispatched only when a body asks for it.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (table, rho_ref): (&Table, f32),
    (capacity, sweeps, jam): (u32, u32, [f32; 3]),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> (Vec<Op>, Vec<Op>, Kept) {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nn, nf) = (nx * ny, (nx + 1) * (ny + 1), (nx + 1) * ny + nx * (ny + 1));
    let w4 = |n: u32| 4 * u64::from(n);
    let bodies = crate::bodies::MAX_BODIES as u32;
    let gsum = gpu.storage("grain sums", w4(5 * nc + GRIP_SUM_WORDS * bodies + 4));
    let fr = gpu.storage("friction rows", w4(grip_at(nx, ny) + nf + GRIP_ROW_WORDS * bodies + nc));
    // Two checkerboards each of cell and corner rows. Each active row carries its index and stiffness.
    let slots = 2 * (nc.div_ceil(2) + nn.div_ceil(2));
    let acc = gpu.storage("friction impulses", w4(2 * nc + nn + 5 + 2 * slots));
    let mats = gpu.storage_init("grain materials", bytemuck::cast_slice(&mats(table, rho_ref, jam)));
    let bufs = [b.parts, b.count, b.kind, b.cell, b.vel, b.phi, &gsum, &fr, &acc, &mats];
    let zero_sums = zero(gpu, &gsum, 5 * nc);
    let list = |gpu: &mut Gpu, source: &str, with: u32| {
        let m = gpu.module("friction", source, 10);
        let cfg = Cfg { b: with, ..cfg };
        let bind = gpu.bind(&m, cfg, params, &bufs);
        let mut ops = vec![zero_sums];
        for (name, n) in [("gather", capacity), ("column", nx), ("compact", capacity), ("corners", nn), ("faces", nf), ("begin", nc + nn), ("apply", nf)] {
            ops.push(Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) });
        }
        let sweep = gpu.pipe(&m, "sweep");
        let colours: Vec<Op> = (0..4u32)
            .map(|a| Op {
                pipe: sweep,
                bind: gpu.bind(&m, Cfg { a, ..cfg }, params, &bufs),
                groups: groups(if a < 2 { nx.div_ceil(2) * ny } else { (nx + 1).div_ceil(2) * (ny + 1) }),
            })
            .collect();
        for _ in 0..sweeps {
            ops.extend_from_slice(&colours);
        }
        if jam[0] > 0.0 {
            ops.push(Op { pipe: gpu.pipe(&m, "jam"), bind, groups: groups(nc) });
        }
        ops.push(Op { pipe: gpu.pipe(&m, "keep"), bind, groups: groups(nc + nn) });
        ops
    };
    let ops = list(gpu, SHADER_OFF, 0);
    let with_bodies = list(gpu, SHADER, 1);
    (
        ops,
        with_bodies,
        Kept {
            #[cfg(not(target_arch = "wasm32"))]
            cell: b.cell.clone(),
            gsum,
            fr,
            acc,
            vel: b.vel.clone(),
            corr: None,
        },
    )
}
