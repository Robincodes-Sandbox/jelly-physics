//! Clumps from a nozzle and lumps from the pen (ADR 0100): a material whose row has `pour = clumps` leaves the hose
//! and the tap as whole blobs, each one connected piece, rather than as rows; one whose row has `piece` is held soft
//! in pieces (`beans.wgsl`), a clump or a few of one, and a pen block is set in lumps.
//!
//! A clump is due once the stream has run its spacing, the larger of its own pixels over the nozzle's width (the plain
//! stream's mass a second) and its length along the aim plus a pixel (a gap before the next). It is placed with its
//! rear at the nozzle as of the moment it fell due, so the clumps of a tick run out from the nozzle in order.

use super::Live;
use crate::Part;
use jp_materials::gel::Pour;

/// The draws of a clump's size and outline and of a lump's seeds (`jp_base::rng`'s purpose).
const PURPOSE_CLUMP: u32 = 100;
/// A clump's diameter at most, pixels: a nozzle wider than this over the width share makes clumps no wider, more
/// often. About 1250 particles, under a third of `POUR_MAX`.
const CLUMP_MAX_PX: f32 = 40.0;
/// A clump's diameter at least, pixels.
const CLUMP_MIN_PX: f32 = 3.0;
/// The most particles a piece holds: past about 500 at the far side of a wide box the position sums in `beans.wgsl`
/// overflow, and past a 12 px radius the inertia does. A larger clump is cut into pieces about this size.
const PIECE_MAX: usize = 120;
/// The stream a nozzle may owe, in clump spacings: a stalled tick spawns no more than this many at once after.
const BACKLOG: f32 = 4.0;
/// A pen block's lumps, pixels across at most: a block of up to `PIECE_MAX` particles is one piece, a bigger one is cut
/// into lumps this size or a little less. A game choice, a set jelly with cracks already in it, so that a dropped
/// block parts along them.
const LUMP_PX: i32 = 10;

/// Where a nozzle is and how it runs: its centre, width in pixels, the aim and across it, the speed, and how far back
/// of the nozzle a clump due now is placed (a tick of travel, less the walk off a wall behind it).
pub(super) struct Nozzle {
    pub c: (f32, f32),
    pub width: i32,
    pub along: (f32, f32),
    pub across: (f32, f32),
    pub speed: f32,
    pub front: f32,
    pub back: f32,
}

impl Live {
    /// The clumps of `material` due this tick from `n` after `dt_s`, onto `new`; never more than `cap` particles in
    /// all, and never part of a clump.
    pub(super) fn clumps(&mut self, new: &mut Vec<Part>, n: &Nozzle, dt_s: f32, material: u16, pour: Pour, cap: usize) {
        let s = self.matter.p.s;
        let Some((m, d)) = self.matter.taken.of(material) else { return };
        let soft = self.matter.taken.is_soft(m);
        let w = n.width.max(1) as f32;
        // The longest spacing a clump can have, which the backlog is counted in.
        let big = (pour.width_share[1] * w).clamp(CLUMP_MIN_PX, CLUMP_MAX_PX) * (1.0 + pour.irregularity);
        let span = (0.25 * std::f32::consts::PI * big * big / w).max(big + 2.0);
        self.clump_run = (self.clump_run + n.speed / s * dt_s).min(BACKLOG * span);
        loop {
            let shape = blob(self.clumps, w, pour);
            let (lo, hi) = shape.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
            let spacing = (shape.len() as f32 / w).max(hi - lo + 2.0);
            if shape.is_empty() || self.clump_run < spacing || new.len() + shape.len() > cap {
                break;
            }
            self.clump_run -= spacing;
            self.clumps += 1;
            // Its rear at the nozzle's front when it fell due, the run since carrying it on.
            let centre = n.front + self.clump_run * s - n.back - (lo - 0.5) * s;
            let start = new.len();
            for p in &shape {
                let (u, v) = (centre + p[0] * s, p[1] * s);
                let x = [n.c.0 + u * n.along.0 + v * n.across.0, n.c.1 + u * n.along.1 + v * n.across.1];
                new.push(self.spawn(x, [n.speed * n.along.0, n.speed * n.along.1], m, d));
            }
            if soft {
                self.hold_soft(&mut new[start..], PIECE_MAX);
            }
        }
    }

    /// A pen block of a soft material held in pieces: one if it is small enough, else set in lumps (`LUMP_PX`), each
    /// one piece. `placed` the block's particles, `w` by `h` pixels.
    pub(super) fn lumps(&mut self, placed: &mut [Part], w: i32, h: i32) {
        let Some(&first) = placed.first() else { return };
        if !self.matter.taken.is_soft(first.m) {
            return;
        }
        if placed.len() <= PIECE_MAX {
            return self.make_pieces(placed, &vec![0; placed.len()], 1);
        }
        let s = self.matter.p.s;
        let (nx, ny) = ((w.max(1) + LUMP_PX - 1) / LUMP_PX, (h.max(1) + LUMP_PX - 1) / LUMP_PX);
        let (lx, ly) = (w.max(1) as f32 / nx as f32, h.max(1) as f32 / ny as f32);
        let (nx, ny) = (nx as usize, ny as usize);
        let (x0, y0) = placed.iter().fold((f32::MAX, f32::MAX), |(a, b), p| (a.min(p.x[0] / s), b.min(p.x[1] / s)));
        // A jittered grid of seeds, one a cell, each particle to its nearest: lumps of about lx by ly, no two alike.
        let key = self.spawned;
        let seeds: Vec<[f32; 2]> = (0..nx * ny)
            .map(|k| {
                let r = |j: u64| unit(key, (k as u64) << 1 | j);
                [x0 + ((k % nx) as f32 + 0.15 + 0.7 * r(0)) * lx, y0 + ((k / nx) as f32 + 0.15 + 0.7 * r(1)) * ly]
            })
            .collect();
        let group: Vec<usize> = placed
            .iter()
            .map(|p| {
                let (x, y) = (p.x[0] / s, p.x[1] / s);
                let (cx, cy) = (((x - x0) / lx) as usize, ((y - y0) / ly) as usize);
                let mut best = (f32::MAX, 0);
                for gy in cy.saturating_sub(1)..(cy + 2).min(ny) {
                    for gx in cx.saturating_sub(1)..(cx + 2).min(nx) {
                        let q = seeds[gy * nx + gx];
                        let d = (q[0] - x).powi(2) + (q[1] - y).powi(2);
                        if d < best.0 {
                            best = (d, gy * nx + gx);
                        }
                    }
                }
                best.1
            })
            .collect();
        self.make_pieces(placed, &group, nx * ny);
    }

    /// One particle of material word `m` at `x` moving at `v`, as the pour and the pen spawn them.
    pub(super) fn spawn(&mut self, x: [f32; 2], v: [f32; 2], m: u32, d: f32) -> Part {
        let m = crate::taken::word(m, crate::taken::seed(self.spawned));
        self.spawned += 1;
        self.matter.grains |= self.matter.taken.is_grain(m);
        self.matter.freezable |= self.matter.taken.freezes(m);
        self.matter.viscous |= self.matter.taken.is_viscous(m);
        self.matter.heat.on |= self.matter.heat.spawns_hot(m);
        Part { x, v, m, d, ..Part::default() }
    }

    /// Holds `parts`, one clump, as soft pieces of at most `max` particles: one piece if it is that small, else cut
    /// round seeds spread over it, each particle to its nearest.
    fn hold_soft(&mut self, parts: &mut [Part], max: usize) {
        let k = parts.len().div_ceil(max).max(1);
        let mut seeds = vec![parts[0].x];
        // Farthest-point seeds: each the particle furthest from those already chosen, so the pieces come out even.
        let mut near: Vec<f32> = parts.iter().map(|p| dist2(p.x, seeds[0])).collect();
        while seeds.len() < k {
            let (i, _) = near.iter().enumerate().fold((0, f32::MIN), |b, (i, &d)| if d > b.1 { (i, d) } else { b });
            seeds.push(parts[i].x);
            for (j, p) in parts.iter().enumerate() {
                near[j] = near[j].min(dist2(p.x, parts[i].x));
            }
        }
        let group: Vec<usize> = parts
            .iter()
            .map(|p| seeds.iter().enumerate().fold((0, f32::MAX), |b, (i, q)| if dist2(p.x, *q) < b.1 { (i, dist2(p.x, *q)) } else { b }).0)
            .collect();
        self.make_pieces(parts, &group, k);
    }

    /// Makes each of the `groups` in `parts` (`group` naming each particle's) a piece: a bean slot of its own and
    /// every particle's place about the piece's centre, pixels. A group of one is left loose.
    fn make_pieces(&mut self, parts: &mut [Part], group: &[usize], groups: usize) {
        let s = self.matter.p.s;
        let mut sum = vec![(0usize, 0.0f64, 0.0f64); groups];
        for (p, &g) in parts.iter().zip(group) {
            sum[g] = (sum[g].0 + 1, sum[g].1 + f64::from(p.x[0] / s), sum[g].2 + f64::from(p.x[1] / s));
        }
        let mut ids = vec![0u32; groups];
        for (g, &(n, _, _)) in sum.iter().enumerate() {
            if n >= 2 {
                ids[g] = (self.matter.beans.n % u64::from(crate::beans::SLOTS)) as u32 + 1;
                self.matter.beans.n += 1;
                self.matter.beans.on = true;
            }
        }
        for (p, &g) in parts.iter_mut().zip(group) {
            let (n, x, y) = sum[g];
            if ids[g] == 0 {
                continue;
            }
            let c = ((x / n as f64) as f32, (y / n as f64) as f32);
            p.b = ids[g];
            p.r = crate::beans::pack(p.x[0] / s - c.0, p.x[1] / s - c.1);
        }
    }
}

/// Clump `k` from a nozzle `w` pixels wide: the pixel centres inside it, (along, across) from its centre in pixels.
/// Its diameter is drawn from the width share; its outline is a circle whose radius strays by the second to fourth
/// harmonics, at most the irregularity.
fn blob(k: u64, w: f32, pour: Pour) -> Vec<[f32; 2]> {
    let [lo, hi] = pour.width_share;
    let d = (w * (lo + (hi - lo) * unit(k, 0))).clamp(CLUMP_MIN_PX, CLUMP_MAX_PX);
    let r = 0.5 * d;
    let harm: Vec<(f32, f32)> = (0..3).map(|j| ((2.0 * unit(k, 1 + 2 * j) - 1.0) / 3.0, std::f32::consts::TAU * unit(k, 2 + 2 * j))).collect();
    let edge = |th: f32| r * (1.0 + pour.irregularity * harm.iter().enumerate().map(|(j, (a, ph))| a * ((j as f32 + 2.0) * th + ph).cos()).sum::<f32>());
    let n = (r * (1.0 + pour.irregularity)).ceil() as i32 + 1;
    // An odd diameter centres on a pixel, an even one between two, so a round clump of either is symmetric.
    let half = if (d.round() as i32) % 2 == 0 { 0.5 } else { 0.0 };
    let mut out = Vec::new();
    for i in -n..=n {
        for j in -n..=n {
            let (u, v) = (i as f32 + half, j as f32 + half);
            if (u * u + v * v).sqrt() <= edge(v.atan2(u)) {
                out.push([u, v]);
            }
        }
    }
    out
}

/// A draw in 0..1 for `n` under `key`.
fn unit(key: u64, n: u64) -> f32 {
    (jp_base::rng::random_u64(0, key, n, PURPOSE_CLUMP) >> 40) as f32 / (1u64 << 24) as f32
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jp_materials::gel::PourKind;

    #[test]
    fn blobs_are_round_enough_and_sized() {
        let pour = Pour { kind: PourKind::Clumps, width_share: [1.4, 1.7], irregularity: 0.06 };
        for k in 0..50 {
            let b = blob(k, 16.0, pour);
            let d = 2.0 * (b.len() as f32 / std::f32::consts::PI).sqrt();
            assert!((0.9 * 1.4 * 16.0..1.1 * 1.7 * 16.0).contains(&d), "clump {k}: {d} px across");
        }
        assert_eq!(blob(3, 16.0, pour), blob(3, 16.0, pour));
        assert!(blob(500, 400.0, pour).len() < 1400);
    }
}
