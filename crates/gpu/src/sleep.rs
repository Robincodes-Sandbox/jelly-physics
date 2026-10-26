//! Sleep on the GPU (ADR 0050 stage B, ADR 0019's `[settle]` settings): an 8 px region still past `settle_s`, judged by
//! its particles' mean drift (ADR 0071: position less its low-passed position, as a speed), whose neighbours are at rest too and whose matter is carried, freezes its particles,
//! and its cells go to the grid as solid, so the active tiles drop them. `shaders/sleep.wgsl` holds the law; this records its three kernels for the end of a live tick and carries the
//! rectangles that wake what they touch.

use crate::kernels::{groups, Cfg, Gpu, Op};
use jp_materials::Settings;

/// Words a region keeps (sleep.wgsl `RW`), a region's side in cells, and the wake rectangles a tick carries.
const RW: u32 = 8;
const REGION_CELLS: u32 = 4;
pub(crate) const WAKE_RECTS: usize = 64;

pub(crate) struct Sleep {
    /// `[settle] enabled`: off, nothing is recorded and every particle runs every tick, the parity reference.
    pub on: bool,
    /// Per cell, 1 where a sleeping region holds matter: `classify` makes it SOLID.
    pub rest: wgpu::Buffer,
    reg: wgpu::Buffer,
    wake: wgpu::Buffer,
    /// Per particle, metres: its position smoothed once and twice (sleep.wgsl `track`), not finite until first used.
    track: wgpu::Buffer,
    capacity: u32,
    rects: Vec<[f32; 4]>,
    ops: Vec<Op>,
    regions: u32,
    cells: u32,
}

/// A reading of the sleep: regions asleep, cells held at rest.
#[derive(Clone, Copy, Debug, Default)]
pub struct SleepReading {
    pub regions: u32,
    pub cells: u32,
}

impl Sleep {
    /// The rest cells for a grid of `cells` across and up, then the kernels once the particles and counts exist.
    pub fn rest_buffer(gpu: &Gpu, cells: (u32, u32)) -> wgpu::Buffer {
        gpu.storage("rest cells", 4 * u64::from(cells.0 * cells.1))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(gpu: &mut Gpu, params: &wgpu::Buffer, cells: (u32, u32), rest: wgpu::Buffer, parts: &wgpu::Buffer, count: &wgpu::Buffer, capacity: u32, settings: &Settings) -> Sleep {
        let st = &settings.settle;
        let (nx, ny) = cells;
        let (rx, ry) = (nx.div_ceil(REGION_CELLS), ny.div_ceil(REGION_CELLS));
        let regions = rx * ry;
        let reg = gpu.storage("sleep regions", 4 * u64::from(RW * regions));
        let wake = gpu.storage("wake rects", 16 * (1 + WAKE_RECTS as u64));
        let track = gpu.storage("sleep track", 16 * u64::from(capacity.max(1)));
        gpu.queue.write_buffer(&track, 0, &unset_track(capacity.max(1)));
        let s = settings.pixel_size_m;
        let settle_ticks = (st.settle_s * settings.tick_hz as f32).ceil().clamp(1.0, 1e5) as u32;
        let cfg = Cfg {
            nx,
            ny,
            n: regions,
            a: (st.still_px_s * s).to_bits(),
            b: (st.wake_px_s * s).powi(2).to_bits(),
            c: settle_ticks,
            d: st.margin_px.clamp(0, 7) as u32 | settings.tick_hz.clamp(1, 1000) << 8,
            e: rx,
        };
        let m = gpu.module("sleep", include_str!("shaders/sleep.wgsl"), 6);
        let b = gpu.bind(&m, cfg, params, &[parts, &reg, &rest, count, &wake, &track]);
        let ops = vec![
            Op { pipe: gpu.pipe(&m, "still"), bind: b, groups: groups(capacity) },
            Op { pipe: gpu.pipe(&m, "decide"), bind: b, groups: groups(regions) },
            Op { pipe: gpu.pipe(&m, "commit"), bind: b, groups: groups(regions) },
        ];
        Sleep { on: st.enabled, rest, reg, wake, track, capacity: capacity.max(1), rects: Vec::new(), ops, regions, cells: nx * ny }
    }

    /// Wakes what touches the rectangle, metres x0, y0, x1, y1, with the next tick. Past `WAKE_RECTS` the last
    /// widens.
    pub fn wake(&mut self, r: [f32; 4]) {
        if !self.on || !r.iter().all(|v| v.is_finite()) || r[2] < r[0] || r[3] < r[1] {
            return;
        }
        let full = self.rects.len() >= WAKE_RECTS;
        match self.rects.last_mut() {
            Some(e) if full => *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])],
            _ => self.rects.push(r),
        }
    }

    /// The tick's rectangles to the GPU, then cleared; before the tick is submitted.
    pub fn prepare(&mut self, gpu: &Gpu) {
        if !self.on {
            return;
        }
        let mut w = vec![[self.rects.len() as f32, 0.0, 0.0, 0.0]];
        w.extend_from_slice(&self.rects);
        gpu.queue.write_buffer(&self.wake, 0, bytemuck::cast_slice(&w));
        self.rects.clear();
    }

    pub fn encode(&self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>) {
        if self.on {
            gpu.encode(pass, &self.ops);
        }
    }

    /// The kernels under one phase name, for profiling.
    pub fn plan(&self) -> Vec<(&'static str, &Op)> {
        self.ops.iter().map(|op| ("sleep", op)).collect()
    }

    /// Everything awake and no cell held: for a reset, or sleep switched off.
    pub fn clear(&mut self, gpu: &Gpu) {
        gpu.queue.write_buffer(&self.reg, 0, &vec![0u8; 4 * (RW * self.regions) as usize]);
        gpu.queue.write_buffer(&self.rest, 0, &vec![0u8; 4 * self.cells as usize]);
        gpu.queue.write_buffer(&self.track, 0, &unset_track(self.capacity));
        self.rects.clear();
    }

    /// The first `n` particles' track words, (s1, s2) in metres; waits on the device.
    pub fn read_track(&self, gpu: &Gpu, n: u32) -> Result<Vec<[f32; 4]>, String> {
        Ok(bytemuck::pod_collect_to_vec(&gpu.read(&self.track, 16 * u64::from(n.min(self.capacity)))?))
    }

    /// Regions asleep and cells held; waits on the device.
    pub fn read(&self, gpu: &Gpu) -> Result<SleepReading, String> {
        let reg: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&self.reg, 4 * u64::from(RW * self.regions))?);
        let rest: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&self.rest, 4 * u64::from(self.cells))?);
        Ok(SleepReading {
            regions: reg.chunks(RW as usize).filter(|r| r[0] & 1 != 0).count() as u32,
            cells: rest.iter().filter(|&&c| c != 0).count() as u32,
        })
    }
}

/// The track's words for `n` particles before any is seen: a quiet NaN, which fails `still`'s distance test, so a slot
/// starts from its particle.
fn unset_track(n: u32) -> Vec<u8> {
    f32::NAN.to_bits().to_le_bytes().repeat(4 * n as usize)
}
