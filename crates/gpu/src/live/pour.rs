//! Matter in and out of the live view: the nozzle's offers, which pour.wgsl takes where a cell has room, and the
//! kernels that take out what left the world after each tick.

use super::{Live, Rows};
use crate::kernels::{groups, Cfg, Op};
use crate::{GpuMatter, Part};

/// The pour is a nozzle this fraction of the box wide, emitting downward at this fraction of `vref`.
const NOZZLE_WIDTH: f32 = 0.008;
const NOZZLE_SPEED: f32 = 0.25;
/// Nozzle particles offered a tick at most: a 128 px nozzle running a few rows a tick is under 600.
pub(super) const POUR_MAX: u32 = 4096;
/// Particles a cell holds at rest, one a pixel over its two by two: the pour stops adding to a cell at this.
pub(super) const CELL_FULL: u32 = 4;

/// The tally (`Count` in pour.wgsl) holding `np` particles, the candidates' buffer, and the kernels before and after
/// a tick.
pub(super) fn ops(matter: &mut GpuMatter, np: u32) -> (wgpu::Buffer, wgpu::Buffer, Vec<Op>, Vec<Op>) {
    let cap = matter.capacity;
    let g = &mut matter.gpu;
    let tally = g.storage_init("tally", bytemuck::cast_slice(&[np, 0, cap, CELL_FULL, 0, 0, 0, 0]));
    let cand = g.storage("pour candidates", 32 * u64::from(POUR_MAX));
    let moves = g.storage("leavers", 8 * u64::from(cap));
    let m = g.module("pour", include_str!("../shaders/pour.wgsl"), 5);
    let b = g.bind(&m, Cfg::default(), &matter.params, &[&matter.parts, &matter.count, &cand, &tally, &moves]);
    let op = |g: &mut crate::kernels::Gpu, name: &str, n: u32| Op { pipe: g.pipe(&m, name), bind: b, groups: groups(n) };
    let pour = vec![op(g, "pour", POUR_MAX), op(g, "commit", 1)];
    let leave = vec![op(g, "leave_count", cap), op(g, "leave_pair", cap), op(g, "leave_move", cap), op(g, "leave_commit", 1)];
    (tally, cand, pour, leave)
}

impl Live {
    /// The nozzle at `at`: rows of one particle a pixel, a pixel apart along the outflow, so the stream leaves at the
    /// rest spacing whatever the frame rate. The pointer's velocity rides on top. These are offers: pour.wgsl takes
    /// the ones whose cells have room. Returns how many.
    pub(super) fn pour(&mut self, at: (f32, f32), dt_s: f32, width_px: u32) -> u32 {
        let m = &mut self.matter;
        let s = m.p.s;
        let r = if width_px > 0 { (width_px / 2) as i32 } else { (0.5 * NOZZLE_WIDTH * self.ctl.wpx).max(3.0) as i32 };
        let speed = NOZZLE_SPEED * self.ctl.vref;
        self.outflow += speed * dt_s / s;
        let (cx, cy) = (((at.0 - m.p.ox) / s) as i32, ((at.1 - m.p.oy) / s) as i32);
        let (w, h) = (2 * m.cells.0 as i32, 2 * m.cells.1 as i32);
        let edge = 2 * crate::MARGIN + 2;
        let v = [self.ctl.bvx, self.ctl.bvy - speed];
        let mut new = Vec::new();
        while self.outflow >= 1.0 {
            self.outflow -= 1.0;
            // Earlier rows of this frame have already travelled further down.
            let y = cy - self.outflow as i32;
            for x in cx - r..=cx + r {
                let inside = x >= edge && y >= edge && x < w - edge && y < h - edge;
                if !inside || m.solid_px[(y * w + x) as usize] != 0 {
                    continue;
                }
                let py = m.p.oy + (y as f32 + 0.5 - self.outflow.fract()) * s;
                new.push(Part { x: [m.p.ox + (x as f32 + 0.5) * s, py], v, ..Part::default() });
            }
        }
        new.truncate(POUR_MAX as usize);
        if !new.is_empty() {
            m.gpu.queue.write_buffer(&self.cand, 0, bytemuck::cast_slice(&new));
        }
        new.len() as u32
    }

    /// The CPU's pour for one tick, as `run_pours` spawns it from a fresh `Command::Pour`: the rows owed this tick
    /// at the row rate, each `width` particles at pixel centres moving down at the row rate. Returns how many.
    pub(super) fn pour_rows(&mut self, r: Rows, dt_s: f32) -> u32 {
        let m = &mut self.matter;
        let s = m.p.s;
        let speed = r.rows_per_s * s;
        let mut owed = r.rows_per_s * dt_s;
        let mut new = Vec::new();
        while owed >= 1.0 {
            owed -= 1.0;
            let y = (r.y as f32 + 0.5) * s - owed * s;
            for x in r.x..r.x + r.width {
                new.push(Part { x: [(x as f32 + 0.5) * s, y], v: [0.0, -speed], ..Part::default() });
            }
        }
        new.truncate(POUR_MAX as usize);
        if !new.is_empty() {
            m.gpu.queue.write_buffer(&self.cand, 0, bytemuck::cast_slice(&new));
        }
        new.len() as u32
    }
}
