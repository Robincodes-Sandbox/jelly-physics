//! Edits from the pointer between ticks: ground drawn or erased in place, liquid placed at rest, and matter erased.
//! Each goes to the GPU with the next tick, as the CPU's commands do.

use super::look::{terrain_at, terrain_word};
use super::Live;
use crate::Part;

/// Eraser rectangles a tick carries (pour.wgsl `ERASE_RECTS`): a 128 px round brush is 128 rows a stamp.
pub(crate) const ERASE_RECTS: usize = 1024;

impl Live {
    /// The world pixels `w` by `h` from (x0, y0), y up, made fixed ground in the colour given, or cleared where
    /// `None`. The solver's terrain and the picture's both change; matter caught inside leaves with the next tick.
    pub fn set_ground(&mut self, x0: i32, y0: i32, w: usize, h: usize, colours: &[Option<[u8; 3]>]) {
        let solid: Vec<bool> = colours.iter().map(Option::is_some).collect();
        self.matter.set_ground(x0, y0, w, h, &solid);
        let s = self.matter.p.s;
        self.matter.sleep.wake([x0 as f32 * s, y0 as f32 * s, (x0 + w as i32) as f32 * s, (y0 + h as i32) as f32 * s]);
        let lk = &mut self.look;
        let base = terrain_at(lk);
        for y in 0..h as i32 {
            let ly = y0 + y - lk.y0;
            if ly < 0 || ly as usize >= lk.h {
                continue;
            }
            let row = ly as usize * lk.w;
            let (mut lo, mut hi) = (usize::MAX, 0);
            for x in 0..w as i32 {
                let lx = x0 + x - lk.x0;
                if lx < 0 || lx as usize >= lk.w {
                    continue;
                }
                let c = colours.get((y * w as i32 + x) as usize).copied().flatten();
                lk.terrain[row + lx as usize] = c;
                (lo, hi) = (lo.min(lx as usize), hi.max(lx as usize + 1));
            }
            if lo < hi {
                let words: Vec<u32> = lk.terrain[row + lo..row + hi].iter().map(|&c| terrain_word(c)).collect();
                self.matter.gpu.queue.write_buffer(&self.colours, 4 * (base + row + lo) as u64, bytemuck::cast_slice(&words));
            }
        }
    }

    /// The heat tool over the next tick at (x, y) in surface pixels, `width_px` world pixels across: `sign` 1 warms, -1
    /// cools (heat.rs `warm`).
    pub fn warm(&mut self, x: f32, y: f32, width_px: u32, sign: f32) {
        let (wx, wy) = self.to_world(x, y);
        let r = 0.5 * width_px.max(1) as f32 * self.matter.p.s;
        self.matter.heat.warm(wx, wy, r, sign);
        self.matter.sleep.wake([wx - r, wy - r, wx + r, wy + r]);
    }

    /// Takes out the matter in world pixels x0..x1, y0..y1 with the next tick. A tick keeps ERASE_RECTS of them, so a
    /// round brush stays round; past that each further one widens the last.
    pub fn erase(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let s = self.matter.p.s;
        let r = [x0 as f32 * s, y0 as f32 * s, x1 as f32 * s, y1 as f32 * s];
        if r[2] <= r[0] || r[3] <= r[1] {
            return;
        }
        // What stood on the matter taken wakes with it, not only the regions whose count falls.
        self.matter.sleep.wake(r);
        let full = self.erase.len() >= ERASE_RECTS;
        match self.erase.last_mut() {
            Some(e) if full => *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])],
            _ => self.erase.push(r),
        }
    }

    /// The eraser's words for pour.wgsl: the rectangles' bounds, their count, then the rectangles.
    pub(super) fn eraser(rects: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for r in rects {
            b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
        }
        if rects.is_empty() {
            b = [0.0; 4];
        }
        let mut w = vec![b, [rects.len() as f32, 0.0, 0.0, 0.0]];
        w.extend_from_slice(rects);
        w
    }

    /// A particle at rest at the centre of each world pixel in x0..x1, y0..y1 that is not ground, as the CPU's
    /// `Fill` spawns loose matter, of `material` (zero for the reference liquid); nothing for one the GPU does not
    /// take. They join the solver with the next ticks.
    pub fn place(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, material: u16) {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return };
        let (ox, oy) = self.matter.origin_px;
        let g = &self.matter.ground;
        let ph = (g.px.len() / g.w.max(1)) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let (bx, by) = (x - ox, y - oy);
                if bx < 0 || by < 0 || bx >= g.w as i32 || by >= ph || g.px[(by * g.w as i32 + bx) as usize] != 0 {
                    continue;
                }
                let m = crate::taken::word(m, crate::taken::seed(self.spawned));
                self.spawned += 1;
                self.matter.grains |= self.matter.taken.is_grain(m);
                self.matter.freezable |= self.matter.taken.freezes(m);
                self.matter.viscous |= self.matter.taken.is_viscous(m);
                self.matter.heat.on |= self.matter.heat.spawns_hot(m);
                self.placed.push(Part { x: [(x as f32 + 0.5) * s, (y as f32 + 0.5) * s], m, d, ..Part::default() });
            }
        }
    }
}
