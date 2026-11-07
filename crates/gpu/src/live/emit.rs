//! Matter fired from a weapon (pixel-game-4#265): a stream held on, as the hose's jet from a muzzle, and a blob, one
//! clump at a shot. Built on the CPU as the hose's rows are and queued with the pour's candidates, each particle
//! tested first with the pour kernel's own refusals and the caller's, so what the books count is what the GPU takes.

use super::Live;
use super::pour::POUR_MAX;
use crate::Part;
use std::collections::BTreeMap;

/// The most particles one blob holds: half a tick's offers, so a blob and a stream go in the same tick.
pub const BLOB_MAX: u32 = POUR_MAX / 2;
/// The widest stream, pixels.
pub const STREAM_WIDTH_MAX: u32 = 64;
/// How far clear of the muzzle a stream's nearest row starts, in the solver's cells (pixel-game-4#191, ADR 0115): an
/// open cell between the host's last body cell and the matter, so the projection meets a free surface behind the
/// stream, not the body's faces at rest, which pulled a row started a pixel out back to under two-thirds of its speed.
pub const STREAM_CLEAR_CELLS: f32 = 2.0;

/// Where matter leaves a weapon: the muzzle in world metres, the bore's unit direction, the speed and the material.
#[derive(Clone, Copy, Debug)]
pub struct Nozzle {
    pub at_m: [f32; 2],
    pub dir: [f32; 2],
    pub speed_m_s: f32,
    pub material: u16,
}

/// What one emission put into the world: particles, their mass (rho_ref (1 + d) s^3 each, a slice one pixel deep,
/// as the bodies are) and their momentum, N s; and the particles refused (in ground, a body, off the grid, no room).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Emitted {
    pub count: u32,
    pub mass_kg: f64,
    pub momentum_ns: [f64; 2],
    pub refused: u32,
}

/// The streams' parts of a row carried to the next tick, per stream key; and the fastest speed handed over this tick,
/// for the substeps.
#[derive(Default)]
pub(super) struct Emitter {
    owed: BTreeMap<u32, f32>,
    pub(super) speed: f32,
}

impl Live {
    /// The fastest a weapon's matter leaves a nozzle `width_px` wide at ticks of `dt_s`: the hose's ceiling.
    pub fn emit_vmax(&self, dt_s: f32, width_px: u32) -> f32 {
        self.hose_vmax(dt_s, width_px)
    }

    /// How far ahead of the muzzle a stream's nearest row starts past its first pixel, m (`STREAM_CLEAR_CELLS`).
    pub fn stream_clear_m(&self) -> f32 {
        STREAM_CLEAR_CELLS * self.matter.p.h
    }

    /// One particle of `material`'s mass, kg (rho_ref (1 + d) s^3, a slice one pixel deep), and its density offset
    /// `d`; `None` for a material the solver does not take. A blob of m kg is m over this many particles.
    pub fn particle_kg(&self, material: u16) -> Option<(f64, f32)> {
        let (_, d) = self.matter.taken.of(material)?;
        Some((f64::from(self.matter.taken.rho_ref) * (1.0 + f64::from(d)) * f64::from(self.matter.p.s).powi(3), d))
    }

    /// One tick of stream `key` from `n`, `width_px` across the bore: the rows owed at the speed, the part of a row
    /// carried to the next tick, the earliest row furthest out, all clear of the muzzle (`stream_clear_m`) so none starts
    /// in the barrel or against it.
    /// `blocked` refuses a place the caller's bodies hold (metres). Nothing while paused.
    pub fn stream(&mut self, key: u32, n: &Nozzle, width_px: u32, dt_s: f32, blocked: &dyn Fn([f32; 2]) -> bool) -> Emitted {
        let (s, clear) = (self.matter.p.s, self.stream_clear_m());
        let width = width_px.clamp(1, STREAM_WIDTH_MAX) as i32;
        let speed = n.speed_m_s.clamp(0.0, self.hose_vmax(dt_s, width as u32));
        let Some(dir) = unit(n.dir).filter(|_| !self.paused && speed > 0.0 && dt_s > 0.0) else {
            self.emit.owed.remove(&key);
            return Emitted::default();
        };
        let rows_max = (POUR_MAX as i32 / width).max(1) as f32;
        let mut owed = (self.emit.owed.get(&key).copied().unwrap_or(0.0) + speed / s * dt_s).min(rows_max);
        let across = [-dir[1], dir[0]];
        let mut places = Vec::new();
        while owed >= 1.0 {
            owed -= 1.0;
            let ahead = (1.0 + owed) * s + clear;
            for i in 0..width {
                let side = (i - (width >> 1)) as f32 * s;
                places.push([n.at_m[0] + ahead * dir[0] + side * across[0], n.at_m[1] + ahead * dir[1] + side * across[1]]);
            }
        }
        self.emit.owed.insert(key, owed);
        let v = [speed * dir[0], speed * dir[1]];
        let open: Vec<[f32; 2]> = places.iter().copied().filter(|&x| self.open_m(x) && !blocked(x)).collect();
        let room = self.room();
        let refused = places.len() - open.len().min(room);
        let mut out = self.queue(&open[..open.len().min(room)], v, n.material);
        out.refused += refused as u32;
        out
    }

    /// Stops stream `key`: its carried part of a row goes.
    pub fn stream_off(&mut self, key: u32) {
        self.emit.owed.remove(&key);
    }

    /// One blob of `count` particles (at most `BLOB_MAX`) from `n`: the pixel centres nearest a centre one radius and
    /// a pixel ahead of the muzzle, all at the muzzle velocity. Refused whole, nothing placed, if any of them is in
    /// ground, a body (`blocked`), off the grid, or there is no room; or while paused.
    pub fn blob(&mut self, n: &Nozzle, count: u32, dt_s: f32, blocked: &dyn Fn([f32; 2]) -> bool) -> Emitted {
        let s = self.matter.p.s;
        let count = count.min(BLOB_MAX);
        let speed = n.speed_m_s.clamp(0.0, self.hose_vmax(dt_s, 1));
        let Some(dir) = unit(n.dir).filter(|_| !self.paused && count > 0) else { return Emitted::default() };
        let r = (count as f32 / std::f32::consts::PI).sqrt() * s;
        let c = [n.at_m[0] + (r + s) * dir[0], n.at_m[1] + (r + s) * dir[1]];
        let places = clump(c, count, s, (self.matter.p.ox, self.matter.p.oy));
        if places.len() > self.room() || places.iter().any(|&x| !self.open_m(x) || blocked(x)) {
            return Emitted { refused: count, ..Emitted::default() };
        }
        self.queue(&places, [speed * dir[0], speed * dir[1]], n.material)
    }

    /// Particles the queue still takes this tick: no more than a tick's offers, and no more than the slots left
    /// after every particle that may be live (the last count read back and every offer since).
    fn room(&self) -> usize {
        let waiting = self.placed.len() as u64;
        let by_offers = u64::from(POUR_MAX).saturating_sub(waiting);
        let by_slots = u64::from(self.matter.capacity).saturating_sub(u64::from(self.rb.bound) + waiting);
        by_offers.min(by_slots) as usize
    }

    /// Whether world point `x` (metres) is a place the pour kernel takes a particle: inside the grid, clear of its
    /// margin, not in fixed ground (the hose's own test, `jet_shift`).
    fn open_m(&self, x: [f32; 2]) -> bool {
        let (s, g) = (self.matter.p.s, &self.matter.ground);
        let (pw, ph) = (g.w as i32, (g.px.len() / g.w.max(1)) as i32);
        let edge = 2 * crate::MARGIN;
        let px = jp_base::dmath::floor_i32((x[0] - self.matter.p.ox) / s);
        let py = jp_base::dmath::floor_i32((x[1] - self.matter.p.oy) / s);
        px >= edge && py >= edge && px < pw - edge && py < ph - edge && g.px[(py * pw + px) as usize] == 0
    }

    /// `at` as particles of `material` moving at `v`, queued for the next tick's pour, and their books.
    fn queue(&mut self, at: &[[f32; 2]], v: [f32; 2], material: u16) -> Emitted {
        let Some((m, d)) = self.matter.taken.of(material) else {
            return Emitted { refused: at.len() as u32, ..Emitted::default() };
        };
        let mut new: Vec<Part> = Vec::with_capacity(at.len());
        for &x in at {
            let m = crate::taken::word(m, crate::taken::seed(self.spawned));
            self.spawned += 1;
            self.matter.grains |= self.matter.taken.is_grain(m);
            self.matter.freezable |= self.matter.taken.freezes(m);
            self.matter.viscous |= self.matter.taken.is_viscous(m);
            self.matter.heat.on |= self.matter.heat.spawns_hot(m);
            new.push(Part { x, v, m, d, ..Part::default() });
        }
        self.beans_in(&mut new, material);
        let s3 = f64::from(self.matter.p.s).powi(3);
        let rho = f64::from(self.matter.taken.rho_ref);
        let mut out = Emitted { count: new.len() as u32, ..Emitted::default() };
        for p in &new {
            let mass = rho * (1.0 + f64::from(p.d)) * s3;
            out.mass_kg += mass;
            out.momentum_ns[0] += mass * f64::from(p.v[0]);
            out.momentum_ns[1] += mass * f64::from(p.v[1]);
        }
        if !new.is_empty() {
            self.emit.speed = self.emit.speed.max(v[0].hypot(v[1]));
        }
        self.placed.extend(new);
        out
    }
}

/// The `count` pixel centres nearest `c` (metres) on the grid of pixel `s` from origin `o`, nearest first, ties by
/// row then column: the same clump for the same centre.
pub fn clump(c: [f32; 2], count: u32, s: f32, o: (f32, f32)) -> Vec<[f32; 2]> {
    let reach = ((count as f32 / std::f32::consts::PI).sqrt().ceil() as i32) + 2;
    let (cx, cy) = (jp_base::dmath::floor_i32((c[0] - o.0) / s), jp_base::dmath::floor_i32((c[1] - o.1) / s));
    let mut cells: Vec<(f32, i32, i32)> = Vec::with_capacity(((2 * reach + 1) * (2 * reach + 1)) as usize);
    for y in cy - reach..=cy + reach {
        for x in cx - reach..=cx + reach {
            let (px, py) = (o.0 + (x as f32 + 0.5) * s, o.1 + (y as f32 + 0.5) * s);
            cells.push(((px - c[0]).powi(2) + (py - c[1]).powi(2), y, x));
        }
    }
    cells.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    cells.iter().take(count as usize).map(|&(_, y, x)| [o.0 + (x as f32 + 0.5) * s, o.1 + (y as f32 + 0.5) * s]).collect()
}

fn unit(d: [f32; 2]) -> Option<[f32; 2]> {
    let l = d[0].hypot(d[1]);
    (l.is_finite() && l > 0.0).then(|| [d[0] / l, d[1] / l])
}

#[cfg(test)]
mod tests {
    use super::clump;

    /// A clump is `count` distinct pixel centres, as round as the grid allows, the same every time.
    #[test]
    fn a_clump_is_count_distinct_pixels_nearest_its_centre() {
        let s = 0.0375;
        for count in [1u32, 7, 50, 200, 2048] {
            let c = [3.21, 1.07];
            let a = clump(c, count, s, (0.0, 0.0));
            assert_eq!(a.len(), count as usize);
            assert_eq!(a, clump(c, count, s, (0.0, 0.0)));
            let mut keys: Vec<(i64, i64)> = a.iter().map(|p| ((p[0] / s).floor() as i64, (p[1] / s).floor() as i64)).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), count as usize, "distinct pixels");
            let far = a.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(0.0f32, f32::max);
            let r = (count as f32 / std::f32::consts::PI).sqrt() * s;
            assert!(far <= r + 1.5 * s, "{count}: the farthest {far} against radius {r}");
        }
    }
}
