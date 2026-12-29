//! Ground losing its hold (pixel-game-4#224, BRIEF 5.8). Fixed ground is either a root (`FLAG_ANCHORED` alone) or
//! held (`FLAG_HELD` too): held ground stays only while a chain of fixed ground joins it to a root. After an edit takes
//! ground away, `Sim::detach` looks from the pixels beside the cut for a root, and what can no longer reach one falls:
//! solid pieces as bodies (`jp-bodies`), ground that `loosens` as the grain it is packed from.
//!
//! Hold passes from a pixel to the one above it always, and to its other neighbours only when neither loosens: packed
//! sand rests on what is under it but hangs from nothing, so sand left over a hole, or a rock slab hung under sand,
//! has lost its hold. That makes hold directed, so the search is for a root among a pixel's supports, back along the
//! direction hold passes; each search stops at the first root or held pixel it meets and marks the path it found as
//! held, so the searches after it stop sooner. A search that finds nothing has found a whole piece that falls, and
//! what that piece held is searched in turn. A pixel's search visits at most `hold.search_max_px` pixels; one it leaves
//! undecided stays (a game choice: no piece that big falls in one go).
//!
//! The ledger: every pixel taken out goes into a body pixel for pixel, at the same rho s^3 (`Mask::mass`), or comes
//! back as one grain of its debris (ADR 0064's convention: a pixel for a pixel, at the grain's own density).

use crate::{PixelRect, Sim};
use jp_bodies::{Launch, Mask};
use jp_materials::{Family, MaterialId};
use jp_world::{FLAG_ANCHORED, FLAG_HELD, Pixel};

/// A grain loosened from ground that fell, at rest at a pixel's centre, metres; `from` is the ground it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    pub x_m: f32,
    pub y_m: f32,
    pub material: MaterialId,
    pub from: MaterialId,
    /// A hung shape's grain (ADR 0106): its dilation and temperature, C; 0 and None for debris.
    pub dilation: f32,
    pub temp_c: Option<f32>,
}

/// What one `detach` did.
#[derive(Clone, Debug, Default)]
pub struct Detached {
    /// The bodies made, by id.
    pub bodies: Vec<u32>,
    /// The grains to place, which the caller's solver takes.
    pub loose: Vec<Loose>,
    /// The bounds of each piece taken out of the ground, for a caller that keeps a copy of it.
    pub rects: Vec<PixelRect>,
    /// Ground pixels taken out, and their mass as ground, kg.
    pub pixels: u32,
    pub ground_kg: f64,
    /// Of those, the pixels and mass that went into bodies.
    pub body_px: u32,
    pub body_kg: f64,
    /// Pixels the searches visited, and seeds left undecided by `search_max_px`.
    pub searched: u32,
    pub undecided: u32,
}

const UNKNOWN: u8 = 0;
const HELD: u8 = 1;
const FALLING: u8 = 2;

/// Which way hold passes: from a pixel to the one above, or across.
const UP: (i32, i32) = (0, 1);
const STEPS: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), UP];

/// The world's pixels as a dense box, for the searches' marks.
struct Grid {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    state: Vec<u8>,
    seen: Vec<u32>,
    parent: Vec<u32>,
}

impl Grid {
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (i, j) = (x - self.x0, y - self.y0);
        (i >= 0 && j >= 0 && i < self.w && j < self.h).then(|| (j * self.w + i) as usize)
    }
    fn xy(&self, k: usize) -> (i32, i32) {
        (self.x0 + k as i32 % self.w, self.y0 + k as i32 / self.w)
    }
}

/// A pixel of fixed ground: whether it is a root, and whether it loosens.
#[derive(Clone, Copy)]
struct Node {
    root: bool,
    loosens: bool,
}

fn node(sim: &Sim, x: i32, y: i32) -> Option<Node> {
    let p = sim.world.pixel(x, y);
    if p.flags & FLAG_ANCHORED == 0 {
        return None;
    }
    let m = sim.table.get(p.material)?;
    // A hung shape's grains or liquid (ADR 0106) hold as ground packed from a grain does.
    Some(Node { root: p.flags & FLAG_HELD == 0, loosens: m.loosens || m.family != Family::Solid })
}

/// Whether hold passes from a pixel to its neighbour `step` away.
fn passes(from: Node, to: Node, step: (i32, i32)) -> bool {
    step == UP || !(from.loosens || to.loosens)
}

impl Sim {
    /// Marks the fixed ground over `rect` as held (`FLAG_HELD`): it stays only while joined to a root.
    pub fn hold(&mut self, rect: PixelRect) {
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let mut p = self.world.pixel(x, y);
                if p.flags & FLAG_ANCHORED != 0 && p.flags & FLAG_HELD == 0 {
                    p.flags |= FLAG_HELD;
                    self.world.set_pixel(x, y, p);
                }
            }
        }
    }

    /// After edits took the ground over `cut` away: the held ground that lost every root falls, as bodies and grains.
    pub fn detach(&mut self, cut: &[PixelRect]) -> Detached {
        let mut out = Detached::default();
        let Some(mut g) = grid(self) else { return out };
        let mut seeds: Vec<(i32, i32)> = Vec::new();
        for r in cut {
            for y in r.y0 - 1..r.y1 + 1 {
                for x in r.x0 - 1..r.x1 + 1 {
                    if node(self, x, y).is_some() {
                        seeds.push((x, y));
                    }
                }
            }
        }
        seeds.reverse();
        let mut falling: Vec<usize> = Vec::new();
        let mut generation = 0u32;
        let max = self.settings.hold.search_max_px.max(1) as usize;
        while let Some((sx, sy)) = seeds.pop() {
            let Some(s) = g.at(sx, sy) else { continue };
            if g.state[s] != UNKNOWN {
                continue;
            }
            generation += 1;
            let mut visited = vec![s];
            g.seen[s] = generation;
            let mut head = 0;
            let mut found: Option<usize> = None;
            while head < visited.len() && visited.len() <= max {
                let q = visited[head];
                head += 1;
                let (qx, qy) = g.xy(q);
                let Some(qn) = node(self, qx, qy) else { continue };
                if qn.root || g.state[q] == HELD {
                    found = Some(q);
                    break;
                }
                // Back along hold: the neighbours whose hold would pass to q.
                for (dx, dy) in STEPS {
                    let (px, py) = (qx - dx, qy - dy);
                    let Some(p) = g.at(px, py) else { continue };
                    if g.seen[p] == generation || g.state[p] == FALLING {
                        continue;
                    }
                    if let Some(pn) = node(self, px, py)
                        && passes(pn, qn, (dx, dy))
                    {
                        g.seen[p] = generation;
                        g.parent[p] = q as u32;
                        visited.push(p);
                    }
                }
            }
            out.searched += visited.len() as u32;
            if let Some(mut k) = found {
                // The path back to the seed is held.
                while k != s {
                    g.state[k] = HELD;
                    k = g.parent[k] as usize;
                }
                g.state[s] = HELD;
            } else if head < visited.len() {
                // Left undecided: it stays.
                g.state[s] = HELD;
                out.undecided += 1;
            } else {
                // A whole piece with no root among its supports: it falls, and what it held is looked at next.
                for &v in &visited {
                    g.state[v] = FALLING;
                    let (vx, vy) = g.xy(v);
                    for (dx, dy) in STEPS {
                        if let Some(f) = g.at(vx + dx, vy + dy)
                            && g.state[f] == UNKNOWN
                            && node(self, vx + dx, vy + dy).is_some()
                        {
                            seeds.push((vx + dx, vy + dy));
                        }
                    }
                }
                falling.extend(visited);
            }
        }
        if !falling.is_empty() {
            falling.sort_unstable();
            self.fall(&mut g, &falling, &mut out);
        }
        out
    }

    /// Takes the falling pixels out of the ground: each joined run of solid that does not loosen as a body, or as
    /// its debris under `body_min_px`; what loosens as its debris.
    fn fall(&mut self, g: &mut Grid, falling: &[usize], out: &mut Detached) {
        let s = self.settings.pixel_size_m;
        let s3 = f64::from(s).powi(3);
        let body_min = self.settings.hold.body_min_px as usize;
        // Reuse `seen` as the piece each falling pixel joins: 0 none yet.
        for &k in falling {
            g.seen[k] = 0;
        }
        let mut pieces = 0u32;
        let mut stays: Vec<usize> = Vec::new();
        let mut loose_px: Vec<(i32, i32, Pixel)> = Vec::new();
        for &start in falling {
            if g.seen[start] != 0 {
                continue;
            }
            pieces += 1;
            let first = self.world.pixel(g.xy(start).0, g.xy(start).1);
            let loosens = self.table.get(first.material).is_some_and(|m| m.loosens || m.family != Family::Solid);
            // A piece: the falling pixels joined to `start` that loosen as it does.
            let mut piece = vec![start];
            g.seen[start] = pieces;
            let mut head = 0;
            while head < piece.len() {
                let (x, y) = g.xy(piece[head]);
                head += 1;
                for (dx, dy) in STEPS {
                    let Some(n) = g.at(x + dx, y + dy) else { continue };
                    if g.state[n] != FALLING || g.seen[n] != 0 {
                        continue;
                    }
                    let m = self.world.pixel(x + dx, y + dy).material;
                    if self.table.get(m).is_some_and(|m| m.loosens || m.family != Family::Solid) == loosens {
                        g.seen[n] = pieces;
                        piece.push(n);
                    }
                }
            }
            let px: Vec<(i32, i32, Pixel)> = piece.iter().map(|&k| g.xy(k)).map(|(x, y)| (x, y, self.world.pixel(x, y))).collect();
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            let mut ground_kg = 0.0;
            for &(x, y, p) in &px {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                let row_kg = self.table.get(p.material).map_or(0.0, |m| f64::from(m.density_kg_m3) * s3);
                ground_kg += self.hung.get(x, y).map_or(row_kg, |h| f64::from(h.n) * row_kg);
            }
            let has_debris = |sim: &Sim, p: &Pixel| sim.table.get(p.material).and_then(|m| m.debris.as_deref()).and_then(|d| sim.table.id(d)).is_some();
            let crumbles = loosens || (px.len() < body_min && px.iter().all(|(_, _, p)| has_debris(self, p)));
            if !crumbles && self.bodies.len() >= jp_bodies::BODIES_MAX {
                // No room for another body: the piece stays ground, whole, until a later cut beside it.
                stays.extend(piece);
                continue;
            }
            out.ground_kg += ground_kg;
            out.pixels += px.len() as u32;
            out.rects.push(PixelRect { x0, y0, x1, y1 });
            if crumbles {
                loose_px.extend(px);
                continue;
            }
            let (w, h) = (x1 - x0, y1 - y0);
            let mut mask = Mask { w, h, material: vec![0; (w * h) as usize], seed: vec![0; (w * h) as usize], units: None };
            for &(x, y, p) in &px {
                let i = ((y - y0) * w + (x - x0)) as usize;
                mask.material[i] = p.material.0;
                mask.seed[i] = p.seed;
            }
            let kg = mask.mass(&self.table, f64::from(s)).mass_kg;
            if let Some(id) = self.bodies.add(&self.table, &self.settings, mask, x0 as f32 * s, y0 as f32 * s, Launch::default()) {
                out.bodies.push(id);
                out.body_px += px.len() as u32;
                out.body_kg += kg;
            }
        }
        for (x, y, p) in loose_px {
            if let Some(h) = self.hung.take(x, y) {
                // A hung shape's pixel: the grains it was planned as, where they were planned.
                for (fx, fy) in crate::shape::spots(h.n, x, y) {
                    out.loose.push(Loose {
                        x_m: (x as f32 + fx) * s,
                        y_m: (y as f32 + fy) * s,
                        material: p.material,
                        from: p.material,
                        dilation: h.dilation,
                        temp_c: h.temp_c,
                    });
                }
                continue;
            }
            let Some(debris) = self.table.get(p.material).and_then(|m| m.debris.as_deref()).and_then(|d| self.table.id(d)) else { continue };
            out.loose.push(Loose { x_m: (x as f32 + 0.5) * s, y_m: (y as f32 + 0.5) * s, material: debris, from: p.material, dilation: 0.0, temp_c: None });
        }
        stays.sort_unstable();
        for &k in falling.iter().filter(|k| stays.binary_search(k).is_err()) {
            let (x, y) = g.xy(k);
            self.world.set_pixel(x, y, Pixel::default());
        }
        self.band = None;
    }
}

/// The dense box over the world's chunks, or None for an empty world.
fn grid(sim: &Sim) -> Option<Grid> {
    let c = jp_world::CHUNK_SIZE;
    let keys: Vec<_> = sim.world.chunks().map(|(k, _)| *k).collect();
    let (kx0, kx1) = (keys.iter().map(|k| k.x).min()?, keys.iter().map(|k| k.x).max()?);
    let (ky0, ky1) = (keys.iter().map(|k| k.y).min()?, keys.iter().map(|k| k.y).max()?);
    let (w, h) = ((kx1 - kx0 + 1) * c, (ky1 - ky0 + 1) * c);
    let n = (w * h) as usize;
    Some(Grid { x0: kx0 * c, y0: ky0 * c, w, h, state: vec![UNKNOWN; n], seen: vec![0; n], parent: vec![0; n] })
}
