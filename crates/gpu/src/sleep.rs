//! Sleep on the GPU (ADR 0050 stage B, ADR 0019's `[settle]` settings): an 8 px region still past `settle_s`, judged by
//! its particles' mean velocity, whose neighbours are at rest too and whose matter is carried, freezes its particles,
//! and its cells go to the grid as solid, so the active tiles drop them. `shaders/sleep.wgsl` holds the law; this records its three kernels for the end of a live tick and carries the
//! rectangles that wake what they touch. Settle mode (ADR 0116) rides on it: each region's age since it was last
//! disturbed, the damping past the full window, and a summary of the regions for the world's "settled" signal.

use crate::kernels::{Cfg, Gpu, Op, groups};
use jp_materials::Settings;

/// Words a region keeps (sleep.wgsl `RW`), a region's side in cells, and the wake rectangles a tick carries.
const RW: u32 = 12;
const REGION_CELLS: u32 = 4;
pub(crate) const WAKE_RECTS: usize = 64;
/// The settle mode buffer's words (sleep.wgsl `mode`): eight of parameters, then the summary, padded.
// The summary stays at 8..16. Optional regional controls occupy 16..88.
pub(crate) const MODE_WORDS: usize = 24 + 64;
const PARAM_WORDS: usize = 8;
/// The summary's offset in the buffer and its bytes: what the live view's readback copies.
pub(crate) const SUMMARY_AT: u64 = 4 * PARAM_WORDS as u64;
pub(crate) const SUMMARY_BYTES: u64 = 32;
const NONE: u32 = u32::MAX;

pub(crate) struct Sleep {
    /// `[settle] enabled`: off, nothing is recorded and every particle runs every tick, the parity reference.
    pub on: bool,
    /// Per cell, 1 where a sleeping region holds matter: `classify` makes it SOLID.
    pub rest: wgpu::Buffer,
    reg: wgpu::Buffer,
    wake: wgpu::Buffer,
    rects: Vec<[f32; 4]>,
    ops: Vec<Op>,
    regions: u32,
    cells: u32,
    /// Settle mode's parameters then summary (ADR 0116), and what the parameters are with it on.
    pub(crate) mode: wgpu::Buffer,
    params_on: [u32; PARAM_WORDS],
    pub(crate) tick_hz: u32,
    /// The last summary the live view's readback picked up.
    pub(crate) last: SettleReading,
    across: u32,
}

/// Settle mode's summary of the regions holding matter (ADR 0116): on the full sim, settling (in the damping's ramp and
/// the quiet time after it), asleep, and the age in ticks of the youngest awake one and of the youngest at all (None
/// when there is none); and quiet: awake past the quiet age, nothing faster than the quiet speed near them for that
/// long, held awake only by the slow motion sleep must not cut off (water seeping into sand arrives in regions asleep,
/// and an arrival wakes its region). They run the damped sim and count as at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SettleReading {
    pub full: u32,
    pub settling: u32,
    pub asleep: u32,
    pub awake_age: Option<u32>,
    pub age: Option<u32>,
    pub quiet: u32,
    /// Whether a tick's summary has been read since the start; before it nothing is known to be at rest.
    pub read: bool,
}

impl SettleReading {
    /// From the summary's words.
    pub(crate) fn from_words(w: &[u32]) -> SettleReading {
        let opt = |v: u32| (v != NONE).then_some(v);
        match w {
            [full, settling, asleep, awake, age, quiet, ..] => {
                SettleReading { full: *full, settling: *settling, asleep: *asleep, awake_age: opt(*awake), age: opt(*age), quiet: *quiet, read: true }
            }
            _ => SettleReading::default(),
        }
    }

    /// From the summary's bytes, little endian.
    pub(crate) fn from_bytes(b: &[u8]) -> SettleReading {
        let w: Vec<u32> = b.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        SettleReading::from_words(&w)
    }

    /// Settled: a summary read, and every region holding matter asleep or quiet, so nothing moves faster than the quiet
    /// speed until something disturbs it.
    pub fn settled(&self) -> bool {
        self.read && self.full == 0 && self.settling == 0
    }
}

/// A reading of the sleep: regions asleep, cells held at rest, and settle mode's summary.
#[derive(Clone, Copy, Debug, Default)]
pub struct SleepReading {
    pub regions: u32,
    pub cells: u32,
    pub settle: SettleReading,
}

impl Sleep {
    /// The rest cells for a grid of `cells` across and up, then the kernels once the particles and counts exist.
    pub fn rest_buffer(gpu: &Gpu, cells: (u32, u32)) -> wgpu::Buffer {
        gpu.storage("rest cells", 4 * u64::from(cells.0 * cells.1))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gpu: &mut Gpu,
        params: &wgpu::Buffer,
        cells: (u32, u32),
        rest: wgpu::Buffer,
        parts: &wgpu::Buffer,
        count: &wgpu::Buffer,
        capacity: u32,
        settings: &Settings,
    ) -> Sleep {
        let st = &settings.settle;
        let (nx, ny) = cells;
        let (rx, ry) = (nx.div_ceil(REGION_CELLS), ny.div_ceil(REGION_CELLS));
        let regions = rx * ry;
        let reg = gpu.storage("sleep regions", 4 * u64::from(RW * regions));
        let wake = gpu.storage("wake rects", 16 * (1 + WAKE_RECTS as u64));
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
        let params_on = mode_params(settings);
        let mode = gpu.storage_init("settle mode", bytemuck::cast_slice(&mode_words(params_on, settings.settle_mode.enabled)));
        let m = gpu.module("sleep", include_str!("shaders/sleep.wgsl"), 6);
        let b = gpu.bind(&m, cfg, params, &[parts, &reg, &rest, count, &wake, &mode]);
        let ops = vec![
            Op { pipe: gpu.pipe(&m, "still"), bind: b, groups: groups(capacity) },
            Op { pipe: gpu.pipe(&m, "decide"), bind: b, groups: groups(regions) },
            Op { pipe: gpu.pipe(&m, "commit"), bind: b, groups: groups(regions) },
        ];
        let tick_hz = settings.tick_hz.clamp(1, 1000);
        Sleep {
            on: st.enabled,
            rest,
            reg,
            wake,
            rects: Vec::new(),
            ops,
            regions,
            cells: nx * ny,
            mode,
            params_on,
            tick_hz,
            last: SettleReading::default(),
            across: rx,
        }
    }

    /// Settle mode on or off from the next tick (ADR 0116); off, no region is ever past its full window.
    pub fn set_mode(&self, gpu: &Gpu, on: bool) {
        gpu.queue.write_buffer(&self.mode, 0, bytemuck::cast_slice(&mode_words(self.params_on, on)[..PARAM_WORDS]));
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
        self.rects.clear();
        self.last = SettleReading::default();
    }

    /// Every region's words as sleep.wgsl keeps them (`RW` each) and the regions across, for diagnosis; waits on the
    /// device.
    pub fn read_regions(&self, gpu: &Gpu) -> Result<(Vec<u32>, u32), String> {
        Ok((bytemuck::pod_collect_to_vec(&gpu.read(&self.reg, 4 * u64::from(RW * self.regions))?), self.across))
    }

    /// Regions asleep and cells held; waits on the device.
    pub fn read(&self, gpu: &Gpu) -> Result<SleepReading, String> {
        let reg: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&self.reg, 4 * u64::from(RW * self.regions))?);
        let rest: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&self.rest, 4 * u64::from(self.cells))?);
        let mode: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&self.mode, 4 * MODE_WORDS as u64)?);
        Ok(SleepReading {
            regions: reg.chunks(RW as usize).filter(|r| r[0] & 1 != 0).count() as u32,
            cells: rest.iter().filter(|&&c| c != 0).count() as u32,
            settle: SettleReading::from_words(&mode[PARAM_WORDS..]),
        })
    }
}

/// Settle mode's parameters for the GPU: the full window and the ramp in ticks, the damping's factor a tick at full
/// rate, the disturbing speed squared in m^2/s^2 as f32 bits, the quiet age in ticks and the quiet speed squared.
fn mode_params(settings: &Settings) -> [u32; PARAM_WORDS] {
    let sm = &settings.settle_mode;
    let (full, ramp, quiet) = sm.ticks(settings.tick_hz);
    let sq = |px_s: f32| {
        let v = if px_s.is_finite() { px_s.clamp(0.0, 1.0e5) } else { 1.0e5 } * settings.pixel_size_m;
        (v * v).to_bits()
    };
    [full, ramp, sm.damping_per_tick(settings.tick_hz).to_bits(), sq(sm.disturb_px_s), full + ramp + quiet, sq(sm.quiet_px_s), 0, 0]
}

/// The buffer's words: off, the full window never ends and nothing is ever quiet; the summary starts empty.
fn mode_words(on_params: [u32; PARAM_WORDS], on: bool) -> [u32; MODE_WORDS] {
    let mut w = [0u32; MODE_WORDS];
    w[..PARAM_WORDS].copy_from_slice(&on_params);
    if !on {
        w[0] = NONE;
        w[4] = NONE;
    }
    w[PARAM_WORDS + 3] = NONE;
    w[PARAM_WORDS + 4] = NONE;
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_reads_back_and_off_never_settles() {
        let r = SettleReading::from_words(&[0, 0, 7, NONE, 400, 2, 0, 0]);
        assert!(r.settled());
        assert_eq!((r.asleep, r.awake_age, r.age, r.quiet), (7, None, Some(400), 2));
        assert!(!SettleReading::from_words(&[1, 0, 7, 3, 3, 0]).settled());
        assert!(!SettleReading::default().settled(), "nothing read, nothing known at rest");
        let p = [180, 60, 0, 0, 270, 0, 0, 0];
        assert_eq!((mode_words(p, false)[0], mode_words(p, false)[4]), (NONE, NONE));
        assert_eq!((mode_words(p, true)[0], mode_words(p, true)[4]), (180, 270));
    }
}
