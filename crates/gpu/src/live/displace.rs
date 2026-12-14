//! Route loose matter out of walls added by the sandbox. Work once per batch
//! of edits, on the terrain mask already held by the host. No particle readback.

use super::{Live, shape::SHAPE_MARK};
use crate::ground::Ground;

impl Live {
    /// As set_ground, but remember the pixels which actually close. Existing
    /// walls, including the platforms a ring meets, must stay barriers.
    pub fn paint_ground(&mut self, x0: i32, y0: i32, w: usize, h: usize, colours: &[Option<[u8; 3]>]) {
        if (self.rb.bound > 0 || !self.placed.is_empty()) && w > 0 {
            let g = &self.matter.ground;
            let (ox, oy) = self.matter.origin_px;
            for (i, colour) in colours.iter().take(w * h).enumerate() {
                if colour.is_none() {
                    continue;
                }
                let x = (x0 - ox + (i % w) as i32) as usize;
                let y = (y0 - oy + (i / w) as i32) as usize;
                if x < g.w && y < g.rows() && g.px[y * g.w + x] == 0 {
                    self.covered.push(y * g.w + x);
                }
            }
        }
        self.set_ground(x0, y0, w, h, colours);
    }

    pub(super) fn prepare_displacement(&mut self) -> bool {
        if self.covered.is_empty() || self.paused || (self.hold_matter && self.placed.is_empty()) {
            return false;
        }
        let m = &self.matter;
        let routes = routes(&m.ground, &self.covered, (-m.origin_px.1).max(0) as usize);
        // place() can queue several ticks of particles. Relocate those before
        // pour rejects them against the new wall, including on the first tick.
        let g = &m.ground;
        let (ox, oy) = m.origin_px;
        for p in &mut self.placed {
            let x = ((p.x[0] / m.p.s).floor() as i32 - ox) as usize;
            let y = ((p.x[1] / m.p.s).floor() as i32 - oy) as usize;
            if x >= g.w || y >= g.rows() || g.px[y * g.w + x] == 0 {
                continue;
            }
            let w = g.w / 2;
            let dst = routes[y / 2 * w + x / 2] as usize;
            if dst > NEW as usize {
                // A displaced placement is already part of the volume being
                // moved. Do not turn it into an extra pressurised inlet.
                let temp = if p.cu[1].abs() == SHAPE_MARK { p.cu[0] } else { f32::NAN };
                p.cu = [temp, -SHAPE_MARK];
                let jitter = |v: u32| 0.125 + 0.75 * (v & 255) as f32 / 255.;
                let seed = ((y * g.w + x) as u32).wrapping_mul(2_654_435_761);
                p.x[0] = ((2 * (dst % w) + x % 2) as f32 + ox as f32 + jitter(seed >> 8)) * m.p.s;
                p.x[1] = ((2 * (dst / w) + y % 2) as f32 + oy as f32 + jitter(seed >> 16)) * m.p.s;
            }
        }
        if self.hold_matter {
            return false;
        }
        self.covered.clear();
        if self.rb.bound == 0 {
            return false;
        }
        // classify writes all of kind in the first substep, before any other
        // reader. Never borrow this scratch while paused or holding matter.
        m.gpu.queue.write_buffer(&m.kind, 0, bytemuck::cast_slice(&routes));
        true
    }
}

const OPEN: u32 = 0;
const VENTED: u32 = 1;
const BLOCKED: u32 = 2;
const NEW: u32 = 3;

// A destination is a complete, open pressure cell. Prefer a path to the
// surface, so stamping a closed ring does not inject new volume into it.
fn routes(g: &Ground, covered: &[usize], floor: usize) -> Vec<u32> {
    let (w, h) = (g.w / 2, g.rows() / 2);
    let mut map = vec![BLOCKED; w * h];
    let mut queue = Vec::new();
    for y in floor.div_ceil(2).max(2)..h - 1 {
        for x in 2..w - 3 {
            let k = 2 * (y * g.w + x);
            if [k, k + 1, k + g.w, k + g.w + 1].iter().all(|&p| g.at(p) == 0) {
                if y == h - 2 {
                    queue.push(y * w + x);
                    map[y * w + x] = VENTED;
                } else {
                    map[y * w + x] = OPEN;
                }
            }
        }
    }
    let cells = || covered.iter().copied().filter(|&p| g.px[p] != 0).map(|p| p / g.w / 2 * w + (p % g.w) / 2);
    for c in cells() {
        if c >= w && c < (h - 1) * w && c % w > 0 && c % w < w - 1 {
            map[c] = NEW;
        }
    }
    let adjacent = |i: usize| [i + w, i - 1, i + 1, i - w];
    let mut head = 0;
    while head < queue.len() {
        for j in adjacent(queue[head]) {
            if map[j] == OPEN {
                map[j] = VENTED;
                queue.push(j);
            }
        }
        head += 1;
    }
    // Multi-source flood through the new wall only. A stamp wholly
    // inside a sealed vessel displaces into that same vessel.
    let mut loads = vec![0u16; map.len()];
    for outlet in [VENTED, OPEN] {
        queue.clear();
        for c in cells() {
            if map[c] == NEW
                && let Some(j) = adjacent(c).into_iter().find(|&j| map[j] == outlet)
            {
                map[c] = j as u32;
                queue.push(c);
            }
        }
        let mut head = 0;
        while head < queue.len() {
            let i = queue[head];
            for j in adjacent(i) {
                if map[j] == NEW {
                    map[j] = map[i];
                    queue.push(j);
                }
            }
            head += 1;
        }
        // Several trails can end at a single narrow opening. Spread the
        // displaced cells across connected neighbours in the same region.
        // Limit the search to a patch of about eight pressure cells radius.
        let mut patch = Vec::new();
        for &src in &queue {
            let root = map[src] as usize;
            patch.clear();
            patch.push(root);
            map[root] = BLOCKED;
            let mut best = root;
            let mut at = 0;
            while at < patch.len().min(128) && loads[best] > 0 {
                for j in adjacent(patch[at]) {
                    if map[j] == outlet {
                        map[j] = BLOCKED;
                        patch.push(j);
                        if loads[j] < loads[best] {
                            best = j;
                        }
                    }
                }
                at += 1;
            }
            for &j in &patch {
                map[j] = outlet;
            }
            map[src] = best as u32;
            loads[best] = loads[best].saturating_add(1);
        }
    }
    map
}
