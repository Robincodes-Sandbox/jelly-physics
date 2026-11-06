//! Bodies in the viscous solve (`shaders/bodyvisc.wgsl`): a body is a moving wall to the viscous rows, its own row
//! solved after each colour of each sweep, the impulse booked with the pressure's (ADR 0042) and each body stiffened in
//! the projection as the viscous faces beside it are (ADR 0047). Encoded only while there are bodies and a viscous
//! liquid; otherwise viscosity.rs's sweeps run alone and nothing here is touched.

use crate::bodies::GpuBodies;
use crate::kernels::{Cfg, Dispatch, Gpu, Op};

/// The buffers the body rows read and write besides the bodies' own.
pub(crate) struct Bufs<'a> {
    pub solid: &'a wgpu::Buffer,
    /// The viscous faces with a row a body at the tail (viscosity.rs).
    pub fv: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub count: &'a wgpu::Buffer,
    pub cell: &'a wgpu::Buffer,
    pub slip: &'a wgpu::Buffer,
}

/// Sets `bodies.stiffen` and `bodies.visc`, the latter `sweeps` (viscosity.rs's faces then the colours of each sweep)
/// with a body row after each colour.
pub(crate) fn attach(gpu: &mut Gpu, params: &wgpu::Buffer, cfg: Cfg, b: Bufs, bodies: &mut GpuBodies, sweeps: &[Op]) {
    let src = concat!(include_str!("shaders/visc_wall.wgsl"), include_str!("shaders/bodyvisc.wgsl"));
    let m = gpu.module("bodyvisc", src, 9);
    let bufs = [b.solid, &bodies.table, &bodies.entries, b.fv, b.vel, b.count, &bodies.forces, b.cell, b.slip];
    let bind = gpu.bind(&m, cfg, params, &bufs);
    let each = Dispatch::Indirect(bodies.couple_args);
    let mut op = |name: &str| Op { pipe: gpu.pipe(&m, name), bind, groups: each };
    bodies.stiffen = vec![op("stiffen")];
    let (open, body, close) = (op("vopen"), op("vbody"), op("vclose"));
    let Some((faces, pairs)) = sweeps.split_first() else { return };
    let mut visc = vec![*faces, open];
    for half in pairs {
        visc.extend([*half, body]);
    }
    visc.extend([close, bodies.kick, bodies.face]);
    bodies.visc = visc;
}
