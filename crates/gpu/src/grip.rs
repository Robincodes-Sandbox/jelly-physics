//! A body's faces in the grains' friction (`matter.body_friction`, ADR 0121, `shaders/grip.wgsl`): before the
//! friction, the bodies' velocity and mobility and each face's body into the rows; after it, the rows' impulses on
//! the bodies' faces into their force sums, then the kick and the faces at the new velocity. Encoded only with bodies
//! on grains, so a box without them runs the substep it always did.

use crate::bodies::{GpuBodies, MAX_BODIES};
use crate::friction::{Kept, grip_at};
use crate::kernels::{Cfg, Gpu, Op, groups};

/// The bodies' dispatches round the friction, both empty when off.
#[derive(Default)]
pub(crate) struct Grip {
    /// Before the friction: the bodies' records, then the faces' marks.
    pub pre: Vec<Op>,
    /// After the friction and the lock's `after`: the push, the kick, the faces.
    pub post: Vec<Op>,
}

/// The buffers grip.wgsl binds besides the friction's and the bodies'.
pub(crate) struct Bufs<'a> {
    pub solid: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
}

impl Grip {
    pub fn new(gpu: &mut Gpu, on: bool, params: &wgpu::Buffer, cfg: Cfg, b: Bufs, (kept, bodies): (&Kept, &GpuBodies)) -> Self {
        if !on {
            return Self::default();
        }
        let (nx, ny) = (cfg.nx, cfg.ny);
        let nf = (nx + 1) * ny + nx * (ny + 1);
        let source = concat!(include_str!("shaders/grip_layout.wgsl"), include_str!("shaders/grip.wgsl"));
        let m = gpu.module("grip", source, 7);
        let bufs = [b.solid, b.kind, &bodies.table, &kept.fr, &kept.gsum, &kept.acc, &bodies.forces];
        let bind = gpu.bind(&m, Cfg { c: grip_at(nx, ny), ..cfg }, params, &bufs);
        let op = |gpu: &mut Gpu, name: &str, n: u32| Op { pipe: gpu.pipe(&m, name), bind, groups: groups(n) };
        let pre = vec![op(gpu, "open", MAX_BODIES as u32), op(gpu, "mark", nf)];
        let post = vec![op(gpu, "push", nf), bodies.kick, bodies.face];
        Self { pre, post }
    }

    pub fn on(&self) -> bool {
        !self.pre.is_empty()
    }
}
