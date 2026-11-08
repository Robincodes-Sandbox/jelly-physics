//! The bearing lock (`matter.bearing_lock`, ADR 0119, lock.wgsl): grain cells under a footing within Terzaghi's strip
//! capacity held still, the faces round the locked block out of the projection, so a body stops on them in the
//! coupled solve as on terrain. Recorded apart and encoded only with bodies on grains, so a box without either runs
//! the substep it always did.

use crate::kernels::{Cfg, Gpu, Op, groups};

/// The lock's dispatches and its buffer, both empty when off.
#[derive(Default)]
pub(crate) struct Lock {
    /// Before the right-hand side, after the bodies' faces: the footings, their gate, the locked cells and the held
    /// faces' weights out of the projection.
    pub pre: Vec<Op>,
    /// Before the viscosity and friction: the held faces' weights back.
    pub back: Vec<Op>,
    /// After the friction: the held faces' velocity at zero again.
    pub after: Vec<Op>,
    /// [footing row per column | its load | top matter row | whether it holds | per cell locked].
    buf: Option<wgpu::Buffer>,
}

/// The buffers lock.wgsl binds: the cells' kind, the friction rows (the body marks and the column's weight), the
/// face velocities and the face weights.
pub(crate) struct Bufs<'a> {
    pub kind: &'a wgpu::Buffer,
    pub fr: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub wf: &'a wgpu::Buffer,
}

impl Lock {
    /// The lock's dispatches over `b`, or none when `on` is false (`matter.bearing_lock`).
    pub fn new(gpu: &mut Gpu, on: bool, params: &wgpu::Buffer, cfg: Cfg, b: Bufs) -> Lock {
        if !on {
            return Lock::default();
        }
        let (nx, ny) = (cfg.nx, cfg.ny);
        let (nc, nf) = (nx * ny, (nx + 1) * ny + nx * (ny + 1));
        let lm = gpu.module("lock", include_str!("shaders/lock.wgsl"), 5);
        // No footing (row -1) until the first substep with a body on grains writes it.
        let (n, m) = (nx as usize, nc as usize);
        let rows: Vec<f32> = [vec![-1.0; n], vec![0.0; n], vec![-1.0; n], vec![0.0; n + m]].concat();
        let lk = gpu.storage_init("bearing lock", bytemuck::cast_slice(&rows));
        let bufs = [b.kind, b.fr, b.vel, b.wf, &lk];
        let hold = gpu.pipe(&lm, "hold");
        let held = |gpu: &mut Gpu, a: u32| Op { pipe: hold, bind: gpu.bind(&lm, Cfg { a, ..cfg }, params, &bufs), groups: groups(nf) };
        let b0 = gpu.bind(&lm, Cfg { a: 0, ..cfg }, params, &bufs);
        let pre = vec![
            Op { pipe: gpu.pipe(&lm, "foot"), bind: b0, groups: groups(nx) },
            Op { pipe: gpu.pipe(&lm, "gate"), bind: b0, groups: groups(nx) },
            Op { pipe: gpu.pipe(&lm, "cells"), bind: b0, groups: groups(nc) },
            held(gpu, 0),
        ];
        let back = vec![held(gpu, 1)];
        let after = vec![held(gpu, 2)];
        Lock { pre, back, after, buf: Some(lk) }
    }

    pub fn on(&self) -> bool {
        !self.pre.is_empty()
    }

    /// The last substep's footing columns, those whose footing holds, and the locked cells; None when off.
    pub fn reading(&self, gpu: &Gpu, (nx, ny): (u32, u32)) -> Option<(u32, u32, u32)> {
        let (nx, nc) = (nx as usize, (nx * ny) as usize);
        let raw = gpu.read(self.buf.as_ref()?, 4 * (4 * nx + nc) as u64).ok()?;
        let f: &[f32] = bytemuck::cast_slice(&raw);
        let n = |s: &[f32], gt: f32| s.iter().filter(|&&v| v > gt).count() as u32;
        Some((n(&f[..nx], -0.5), n(&f[3 * nx..4 * nx], 0.5), n(&f[4 * nx..], 0.5)))
    }
}
