//! Bodies as moving terrain on the GPU (ADR 0041, `shaders/bodies.wgsl`): the body's faces hold its velocity, the
//! pressure on them is summed into a force and torque a body, and particles left inside are pushed out. The rigid
//! step itself is the CPU's (rapier, `jp-bodies`); the live view stamps the bodies each tick (`live/bodies.rs`).
//! Each body's velocity is an unknown of the pressure solve (ADR 0042, `shaders/couple.wgsl`). Recorded apart from
//! the substep and encoded only while there are bodies.

use crate::kernels::{Cfg, Dispatch, Gpu, Op, groups};
use bytemuck::{Pod, Zeroable};

/// Bodies the GPU path holds at once: the stamps' words go up to this plus 2.
pub const MAX_BODIES: usize = 256;
/// Words a body in the force sums: force x, y, torque, wet faces.
pub(crate) const FORCE_WORDS: usize = 4;
/// Fixed point of the force sums, units per newton (`FN` in bodies.wgsl).
pub(crate) const FORCE_UNIT: f32 = 1024.0;

/// Cells beside one body in the pressure solve (couple.wgsl's `couple`: sixteen rounds of 256), and in all.
pub(crate) const BODY_ENTRIES: usize = 4096;
pub(crate) const MAX_ENTRIES: usize = 65536;
/// Ticks of the matter's push the GPU keeps for the CPU's late readback (`HIST` in couple.wgsl).
pub(crate) const HIST: usize = 8;

/// Mirrors `Body` in bodies.wgsl and couple.wgsl: the centre of mass, m, the velocity and spin the GPU holds through
/// a tick, the CPU's at its start, W's terms (rho_ref h^2 s over the mass and the inertia), the inverse mass and
/// inertia, half the longest side, m, and the body's entries.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct BodyRow {
    pub com: [f32; 2],
    pub v: [f32; 2],
    pub spin: f32,
    pub cw: f32,
    pub cv: [f32; 2],
    pub wm: f32,
    pub wi: f32,
    pub im: f32,
    pub ii: f32,
    pub rim: f32,
    pub first: u32,
    pub count: u32,
    pub pad: u32,
}

/// Mirrors `Entry` in couple.wgsl: an open cell beside a body, its j (normal x, y and r x n, m, summed over its faces
/// with the body), and whether an earlier body has the same cell.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct Entry {
    pub cell: u32,
    pub turn: u32,
    pub j: [f32; 3],
    pub slot: u32,
    pub pad: [u32; 2],
}

/// The buffers the kernels read and write: the solve's potential `x` and its CG vectors.
pub(crate) struct Bufs<'a> {
    pub solid: &'a wgpu::Buffer,
    pub solid_px: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub x: &'a wgpu::Buffer,
    pub r: &'a wgpu::Buffer,
    pub d: &'a wgpu::Buffer,
    pub q: &'a wgpu::Buffer,
    pub parts: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    /// The grains' friction impulses (friction.rs `Kept::acc`), for their push on bodies (ADR 0105); none for off.
    pub acc: Option<&'a wgpu::Buffer>,
    /// A later round's pressure increment (ADR 0105 fix 3), for `round`.
    pub x_round: &'a wgpu::Buffer,
}

pub(crate) struct GpuBodies {
    pub table: wgpu::Buffer,
    pub forces: wgpu::Buffer,
    pub entries: wgpu::Buffer,
    /// Frame, frame applied, bodies, entries (couple.wgsl).
    pub state: wgpu::Buffer,
    /// Indirect arguments: a workgroup a body; the shared entries' groups, none when no cell is shared.
    pub couple_args: usize,
    pub shared_args: usize,
    /// Before grid.wgsl's right-hand side: gravity, then the faces.
    pub faces: Vec<Op>,
    /// Inside the solve: after each `apply`, q += K d; after `start_r`, r -= K x. Each with the shared entries.
    pub on_d: [Vec<Op>; 2],
    pub on_x: [Vec<Op>; 2],
    /// After the solve, before the gradient: the force sums, the kick, the faces at the new velocity.
    pub solved: Vec<Op>,
    /// After a later round's solve (ADR 0105 fix 3): the increment's push, the kick, the faces.
    pub round: Vec<Op>,
    /// The kick and the faces alone, for the viscous solve's impulse (bodyvisc.rs).
    pub kick: Op,
    pub face: Op,
    /// With a viscous liquid (bodyvisc.rs): each body's stiffness before the faces, and the viscous sweeps with the
    /// bodies in them, in place of viscosity.rs's.
    pub stiffen: Vec<Op>,
    pub visc: Vec<Op>,
    /// After the gather.
    pub end: Vec<Op>,
    /// Clears the force sums, once a tick.
    pub zero: Op,
    /// At a tick's start and end, while there are bodies.
    pub open: Op,
    pub close: Op,
}

/// The dispatches for a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles, with the reference
/// density `rho_ref`.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (rho_ref, capacity): (f32, u32),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> GpuBodies {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nf) = (nx * ny, (nx + 1) * ny + nx * (ny + 1));
    let table = gpu.storage("bodies", (std::mem::size_of::<BodyRow>() * MAX_BODIES) as u64);
    let words = (FORCE_WORDS * MAX_BODIES) as u32;
    let forces = gpu.storage("body forces", 4 * u64::from(words));
    let entries = gpu.storage("body entries", (std::mem::size_of::<Entry>() * MAX_ENTRIES) as u64);
    let jd = gpu.storage("body jd", 16 * MAX_BODIES as u64);
    let seen = gpu.storage("body forces seen", 4 * u64::from(words));
    let hist = gpu.storage("body pushes", (16 * HIST * MAX_BODIES) as u64);
    let state = gpu.storage("body state", 16);
    let (couple_args, shared_args) = (gpu.indirect_args("couple args"), gpu.indirect_args("shared args"));
    let m = gpu.module("bodies", include_str!("shaders/bodies.wgsl"), 9);
    let blank = gpu.storage("no friction impulses", 4 * u64::from(nc + (nx + 1) * (ny + 1) + 1));
    let acc = b.acc.unwrap_or(&blank);
    let bind = gpu.bind(&m, Cfg { a: rho_ref.to_bits(), ..cfg }, params, &[b.solid, b.solid_px, b.vel, b.x, b.parts, b.kind, &table, &forces, acc]);
    let op = |gpu: &mut Gpu, name: &str, n: u32| Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) };
    let face = op(gpu, "faces", nf);
    let force = op(gpu, "force", nc);
    let end = vec![op(gpu, "push", capacity)];
    let cm = gpu.module("couple", include_str!("shaders/couple.wgsl"), 10);
    let cbind = |gpu: &mut Gpu, sign: u32, vin: &wgpu::Buffer, vout: &wgpu::Buffer| {
        gpu.bind(&cm, Cfg { b: sign, ..cfg }, params, &[&table, &entries, b.kind, vin, vout, &jd, &forces, &seen, &hist, &state])
    };
    let (on_dq, on_xr) = (cbind(gpu, 0, b.d, b.q), cbind(gpu, 1, b.x, b.r));
    let (couple, shared) = (gpu.pipe(&cm, "couple"), gpu.pipe(&cm, "couple_shared"));
    let hook = |bind| {
        let c = Op { pipe: couple, bind, groups: Dispatch::Indirect(couple_args) };
        [vec![c], vec![c, Op { pipe: shared, bind, groups: Dispatch::Indirect(shared_args) }]]
    };
    let each = |gpu: &mut Gpu, name: &str| Op { pipe: gpu.pipe(&cm, name), bind: on_dq, groups: groups(MAX_BODIES as u32) };
    let faces = vec![each(gpu, "fall"), face];
    let kick = each(gpu, "kick");
    let mut solved = vec![force, kick, face];
    if b.acc.is_some() {
        solved.insert(1, op(gpu, "react", nf));
    }
    let rbind =
        gpu.bind(&m, Cfg { a: rho_ref.to_bits(), b: 1, ..cfg }, params, &[b.solid, b.solid_px, b.vel, b.x_round, b.parts, b.kind, &table, &forces, acc]);
    let round = vec![Op { pipe: gpu.pipe(&m, "force"), bind: rbind, groups: groups(nc) }, kick, face];
    let (open, close) = (each(gpu, "tick_open"), each(gpu, "tick_close"));
    let zero = zero(gpu, &forces, words);
    GpuBodies {
        table,
        forces,
        entries,
        state,
        couple_args,
        shared_args,
        faces,
        on_d: hook(on_dq),
        on_x: hook(on_xr),
        solved,
        round,
        kick,
        face,
        stiffen: Vec::new(),
        visc: Vec::new(),
        end,
        zero,
        open,
        close,
    }
}
