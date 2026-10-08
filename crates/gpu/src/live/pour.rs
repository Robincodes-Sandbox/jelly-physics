//! Matter in and out of the live view: the pour's offers, spawned by the CPU's rule and claimed by pour.wgsl, and
//! the kernels that take out what left the world after each tick.

use super::{Live, Rows};
use crate::kernels::{groups, Cfg, Op};
use crate::{GpuMatter, Part, PART_BYTES};

/// The default pour is this fraction of the box wide.
const NOZZLE_WIDTH: f32 = 0.008;
/// The viewer's tap (viewer.js ROWS_PER_S): one row a tick at 60 ticks a second, 0.9 m/s at 1.5 cm. At a finer pixel
/// the rows come faster, so the stream keeps its speed in metres.
const TAP_ROWS_PER_S: f32 = 60.0;
const TAP_PIXEL_M: f32 = 0.015;
/// Nozzle particles offered a tick at most: a 128 px nozzle running a few rows a tick is under 600.
pub(super) const POUR_MAX: u32 = 4096;

/// The tally (`Count` in pour.wgsl) holding `np` particles, the candidates' buffer, and the kernels before and after
/// a tick.
pub(super) fn ops(matter: &mut GpuMatter, np: u32, erase: &wgpu::Buffer) -> (wgpu::Buffer, wgpu::Buffer, Vec<Op>, Vec<Op>) {
    let cap = matter.capacity;
    let g = &mut matter.gpu;
    let tally = g.storage_init("tally", bytemuck::cast_slice(&[np, 0, cap, 0, 0, 0, 0, 0]));
    let cand = g.storage("pour candidates", PART_BYTES * u64::from(POUR_MAX));
    let moves = g.storage("leavers", 8 * u64::from(cap));
    let m = g.module("pour", include_str!("../shaders/pour.wgsl"), 9);
    let (state, mats) = (&matter.heat.state, &matter.heat.mats);
    let b = g.bind(&m, Cfg::default(), &matter.params, &[&matter.parts, &matter.count, &cand, &tally, &moves, &matter.ground.solid_pxb, erase, state, mats]);
    let op = |g: &mut crate::kernels::Gpu, name: &str, n: u32| Op { pipe: g.pipe(&m, name), bind: b, groups: groups(n) };
    let pour = vec![op(g, "pour", POUR_MAX), op(g, "commit", 1)];
    let leave = vec![op(g, "leave_count", cap), op(g, "leave_pair", cap), op(g, "leave_move", cap), op(g, "leave_commit", 1)];
    (tally, cand, pour, leave)
}

impl Live {
    /// The pointer's pour: the CPU's rule (`pour_rows`) at the viewer's tap rate, `width_px` wide (zero for a fraction
    /// of the box), centred on `at`, of `material` (`Input::material`). Returns how many.
    pub(super) fn pour(&mut self, at: (f32, f32), dt_s: f32, width_px: u32, material: u16) -> u32 {
        let s = self.matter.p.s;
        let width = if width_px > 0 { width_px as i32 } else { 2 * (0.5 * NOZZLE_WIDTH * self.ctl.wpx).max(3.0) as i32 };
        let (x, y) = (jp_base::dmath::floor_i32(at.0 / s), jp_base::dmath::floor_i32(at.1 / s));
        self.pour_rows(Rows { x: x - (width >> 1), y, width, rows_per_s: TAP_ROWS_PER_S * (TAP_PIXEL_M / s).max(1.0) }, dt_s, material)
    }

    /// The CPU's pour for one tick, as `run_pours` spawns it from a fresh `Command::Pour`: the rows owed this tick
    /// at the row rate, each `width` particles at pixel centres moving down at the row rate, after anything placed.
    /// Returns how many; none of a material the GPU does not take.
    pub(super) fn pour_rows(&mut self, r: Rows, dt_s: f32, material: u16) -> u32 {
        let s = self.matter.p.s;
        let mat = self.matter.taken.of(material);
        let speed = r.rows_per_s * s;
        let mut owed = r.rows_per_s * dt_s;
        let mut new = std::mem::take(&mut self.placed);
        while let Some((m, d)) = mat.filter(|_| owed >= 1.0) {
            owed -= 1.0;
            let y = (r.y as f32 + 0.5) * s - owed * s;
            for x in r.x..r.x + r.width {
                let m = crate::taken::word(m, crate::taken::seed(self.spawned));
                self.spawned += 1;
                self.matter.grains |= self.matter.taken.is_grain(m);
                self.matter.freezable |= self.matter.taken.freezes(m);
                self.matter.viscous |= self.matter.taken.is_viscous(m);
                self.matter.heat.on |= self.matter.heat.spawns_hot(m);
                new.push(Part { x: [(x as f32 + 0.5) * s, y], v: [0.0, -speed], m, d, ..Part::default() });
            }
        }
        self.offer(new)
    }

    /// Writes `new` as this tick's candidates, at most `POUR_MAX`; anything over waits for the next tick.
    pub(super) fn offer(&mut self, mut new: Vec<Part>) -> u32 {
        if new.len() > POUR_MAX as usize {
            self.placed = new.split_off(POUR_MAX as usize);
        }
        if !new.is_empty() {
            self.matter.gpu.queue.write_buffer(&self.cand, 0, bytemuck::cast_slice(&new));
        }
        new.len() as u32
    }
}
