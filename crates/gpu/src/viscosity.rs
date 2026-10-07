//! Implicit viscosity on the GPU (ADR 0039, `shaders/viscosity.wgsl`): the CPU's backward Euler rows, red-black
//! Gauss-Seidel a colour a dispatch. Recorded apart from the substep and encoded only once a viscous liquid is in the
//! box, so thin liquids pay nothing.

use crate::kernels::{groups, Cfg, Gpu, Op};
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
}

/// The viscosity's dispatches for a box of `cfg.nx` by `cfg.ny` cells holding up to `capacity` particles, `sweeps`
/// red-black sweeps; the reference density `rho_ref`. `zero` clears a buffer of n words.
pub(crate) fn ops(
    gpu: &mut Gpu,
    params: &wgpu::Buffer,
    cfg: Cfg,
    b: Bufs,
    (taken, rho_ref): (&Taken, f32),
    (capacity, sweeps): (u32, u32),
    zero: &mut dyn FnMut(&mut Gpu, &wgpu::Buffer, u32) -> Op,
) -> Vec<Op> {
    let (nx, ny) = (cfg.nx, cfg.ny);
    let (nc, nf) = (nx * ny, (nx + 1) * ny + nx * (ny + 1));
    let w4 = |n: u32| 4 * u64::from(n);
    let vsum = gpu.storage("viscosity sums", w4(nc));
    let fv = gpu.storage("viscous faces", w4(2 * nf));
    let mut mats: Vec<[f32; 2]> = taken.viscosity.iter().map(|&mu| [mu, 0.0]).collect();
    mats[0] = [taken.viscosity_min, rho_ref];
    let mats = gpu.storage_init("viscous materials", bytemuck::cast_slice(&mats));
    let m = gpu.module("viscosity", include_str!("shaders/viscosity.wgsl"), 10);
    let bufs = [b.parts, b.count, b.kind, b.cell, b.acc, b.wf, b.vel, &vsum, &fv, &mats];
    let bind = gpu.bind(&m, cfg, params, &bufs);
    let mut ops = vec![zero(gpu, &vsum, nc)];
    for (name, n) in [("gather", capacity), ("faces", nf)] {
        ops.push(Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) });
    }
    let sweep = gpu.pipe(&m, "sweep");
    let colours: Vec<Op> = (0..2u32).map(|a| Op { pipe: sweep, bind: gpu.bind(&m, Cfg { a, ..cfg }, params, &bufs), groups: groups(nf) }).collect();
    for _ in 0..sweeps {
        ops.extend_from_slice(&colours);
    }
    ops
}
