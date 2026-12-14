//! Flatworld on the GPU (pixel-game-4#215, ADR 0138, `[flatworld]`): a local disturbance in the liquid loses the
//! energy a 3D ring carries out of the slice. `shaders/flatworld.wgsl` holds the law; this records its four kernels for
//! the start of a tick and writes the tick's length.

use crate::GpuMatter;
use crate::kernels::{Cfg, Gpu, Op, groups};
use jp_materials::Settings;

/// A block's side in cells: the sleep's 8 px regions.
const BLOCK_CELLS: u32 = 4;

pub(crate) struct Flatworld {
    pub on: bool,
    /// Simulation pixels in two play pixels. Independent of view scale.
    pub pitch_px: i32,
    fresh: bool,
    clock: wgpu::Buffer,
    /// Per block r, r0, q, w (flatworld.wgsl `state`), and the blocks across; none when off.
    state: Option<(wgpu::Buffer, u32)>,
    /// The kernels as `tick_ops` holds them, for the budget's timing.
    ops: Vec<Op>,
}

/// What the law reads, all from the last substep: the particles, the face velocities, the cells' kinds, the
/// pressure potential, the sleep's rest cells and the terrain's cells (bodies among them).
pub(crate) struct Bufs<'a> {
    pub parts: &'a wgpu::Buffer,
    pub vel: &'a wgpu::Buffer,
    pub kind: &'a wgpu::Buffer,
    pub phi: &'a wgpu::Buffer,
    pub rest: &'a wgpu::Buffer,
    pub solid: &'a wgpu::Buffer,
}

impl Flatworld {
    /// The law and its kernels in order, for the tick's ops; none when `[flatworld] on` is false.
    pub fn new(
        gpu: &mut Gpu,
        params: &wgpu::Buffer,
        cells: (u32, u32),
        bufs: Bufs<'_>,
        grain_mask: [u32; 2],
        capacity: u32,
        settings: &Settings,
    ) -> (Flatworld, Vec<Op>) {
        let on = settings.flatworld.on;
        let pitch_px = 2 * (settings.play_pixel_m / settings.pixel_size_m).round().clamp(1., 4.) as i32;
        let clock = gpu.storage("flatworld clock", 8);
        if !on {
            return (Flatworld { on, pitch_px, fresh: true, clock, state: None, ops: Vec::new() }, Vec::new());
        }
        let (nx, ny) = cells;
        let across = nx.div_ceil(BLOCK_CELLS);
        let blocks = across * ny.div_ceil(BLOCK_CELLS);
        let speed = gpu.storage("flatworld speed", 16 * u64::from(blocks));
        let none: Vec<[f32; 4]> = vec![[-1.0, 0.0, 0.0, 0.0]; blocks as usize];
        let state = gpu.storage_init("flatworld state", bytemuck::cast_slice(&none));
        let next = gpu.storage_init("flatworld next", bytemuck::cast_slice(&none));
        let cfg = Cfg {
            nx,
            ny,
            n: blocks,
            // Match the wake threshold at 1.5 cm and scale speed with the square root of length.
            a: (settings.settle.wake_px_s * (settings.pixel_size_m * 0.015).sqrt()).to_bits(),
            b: (0.5 * settings.world_depth_m(ny)).to_bits(),
            c: across,
            d: grain_mask[1],
            e: grain_mask[0],
        };
        let m = gpu.module("flatworld", include_str!("shaders/flatworld.wgsl"), 10);
        let b = gpu.bind(&m, cfg, params, &[bufs.parts, bufs.vel, bufs.kind, bufs.phi, bufs.rest, &speed, &state, &next, &clock, bufs.solid]);
        let ops = vec![
            Op { pipe: gpu.pipe(&m, "mark"), bind: b, groups: groups(blocks) },
            Op { pipe: gpu.pipe(&m, "spread"), bind: b, groups: groups(blocks) },
            Op { pipe: gpu.pipe(&m, "keep"), bind: b, groups: groups(blocks) },
            Op { pipe: gpu.pipe(&m, "damp"), bind: b, groups: groups(capacity) },
        ];
        (Flatworld { on, pitch_px, fresh: true, clock, state: Some((state, across)), ops: ops.clone() }, ops)
    }

    /// The blocks across and each block's r, r0, q, w, for a harness to see what the law found; waits on the device.
    pub fn read(&self, gpu: &Gpu) -> Result<(u32, Vec<[f32; 4]>), String> {
        let Some((buf, across)) = &self.state else { return Ok((0, Vec::new())) };
        Ok((*across, bytemuck::pod_collect_to_vec(&gpu.read(buf, buf.size())?)))
    }

    /// Discard pressure history after a reset or setup load.
    pub fn reset(&mut self) {
        self.fresh = true;
    }

    pub fn prepare(&mut self, gpu: &Gpu, dt_s: f32) {
        if self.on {
            gpu.queue.write_buffer(&self.clock, 0, bytemuck::bytes_of(&[dt_s, f32::from(self.fresh)]));
            self.fresh = false;
        }
    }
}

impl GpuMatter {
    pub fn flatworld_blocks(&self) -> Result<(u32, Vec<[f32; 4]>), String> {
        self.flat.read(&self.gpu)
    }

    /// The law's four kernels (once a tick) timed under "flatworld", as `time` gives it; empty while it is off. Runs
    /// them twice, so the sources move on two ticks' worth: for budgets, not for judged runs.
    pub fn profile_flatworld(&self) -> Result<Vec<(String, f64, usize)>, String> {
        let plan: Vec<(&'static str, &Op)> = self.flat.ops.iter().map(|op| ("flatworld", op)).collect();
        if plan.is_empty() {
            return Ok(Vec::new());
        }
        self.time(&plan)
    }
}
