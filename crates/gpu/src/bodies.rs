//! Bodies as moving terrain on the GPU (ADR 0041, `shaders/bodies.wgsl`): the body's faces hold its velocity, the
//! pressure on them is summed into a force and torque a body, and particles left inside are pushed out. The rigid
//! step itself is the CPU's (rapier, `jp-bodies`); the live view stamps the bodies each tick (`live/bodies.rs`).
//! Recorded apart from the substep and encoded only while there are bodies.

use crate::kernels::{groups, Cfg, Gpu, Op};
use bytemuck::{Pod, Zeroable};

/// Bodies the GPU path holds at once: the stamps' words go up to this plus 2.
pub const MAX_BODIES: usize = 256;
/// Words a body in the force sums: force x, y, torque, wet faces.
pub(crate) const FORCE_WORDS: usize = 4;
/// Fixed point of the force sums, units per newton (`FN` in bodies.wgsl).
pub(crate) const FORCE_UNIT: f32 = 1024.0;

/// Mirrors `Body` in bodies.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct BodyRow {
    pub com: [f32; 2],
    pub v: [f32; 2],
    pub spin: f32,
    pub pad: [f32; 3],
}

/// The buffers the kernels read and write.
pub(crate) struct Bufs<'a> {
    pub solid: &'a wgpu::Buffer,
    pub solid_px: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub phi: &'a wgpu::Buffer,
    pub parts: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
}

pub(crate) struct GpuBodies {
    pub table: wgpu::Buffer,
    pub forces: wgpu::Buffer,
    /// After grid.wgsl's forces, before the right-hand side.
    pub faces: Vec<Op>,
    /// After the gather.
    pub end: Vec<Op>,
    /// Clears the force sums, once a tick.
    pub zero: Op,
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
    let m = gpu.module("bodies", include_str!("shaders/bodies.wgsl"), 8);
    let bind = gpu.bind(&m, Cfg { a: rho_ref.to_bits(), ..cfg }, params, &[b.solid, b.solid_px, b.vel, b.phi, b.parts, b.kind, &table, &forces]);
    let op = |gpu: &mut Gpu, name: &str, n: u32| Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) };
    let faces = vec![op(gpu, "faces", nf)];
    let end = vec![op(gpu, "force", nc), op(gpu, "push", capacity)];
    let zero = zero(gpu, &forces, words);
    GpuBodies { table, forces, faces, end, zero }
}
