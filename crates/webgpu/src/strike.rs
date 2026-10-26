//! Impacts on the matter (ADR 0064): a projectile marched through the world breaks ground and throws grains by each
//! material's `impact_pa`, ricochets off what it cannot break, and hands back the chips it knocked loose. What breaks
//! and what flies is the engine's, the chips too, from the pixel they broke from; the page flies only its projectiles.

use crate::GpuView;
use jp_base::rng::random_u64;
use jp_materials::{Family, MaterialId};
use wasm_bindgen::prelude::*;

/// Fastest a thrown particle leaves an impact, m/s: it rises 1.8 m, inside the demo world, and the solver takes it in
/// few substeps.
const EJECT_MAX_M_S: f32 = 6.0;
/// Share of the energy that breaks a pixel which goes into throwing it.
const EJECT_SHARE: f32 = 0.15;
/// A round meeting a hard solid at less than this angle to its surface glances off it.
const GLANCE_DEG: f32 = 22.0;
/// Solids from this `impact_pa` up are hard enough to glance a round.
const HARD_PA: f32 = 30.0e6;
/// A round meeting an unbreakable solid more squarely than this (cosine to the normal) stops on it.
const STOP_COS: f32 = 0.8;
/// Distance a round loses 1/e of its energy in liquid, m: a rifle round stops in about a metre of water.
const LIQUID_DECAY_M: f32 = 0.3;
/// Fastest a round sets liquid moving, m/s: the splash at entry and the wake along its track. A 4 g round handing its
/// momentum to 3.4 g pixels would throw them at tens of m/s; the real cavity spreads that over many more pixels.
const SPLASH_MAX_M_S: f32 = 2.5;
/// Most liquid pixels one round sets moving, so a burst stays inside the tick's kick rectangles.
const WAKE_PX: usize = 48;
/// Furthest above its landing a sprayed particle looks for a free pixel, px.
const PLACE_CLIMB_PX: i32 = 24;
/// Most sprayed particles joining the solver in one tick; the rest wait, so a burst cannot pack a pile faster than
/// the pressure solve makes room.
const PLACE_PER_TICK: usize = 16;
const CHIP: f32 = 1.0;
const SPARK: f32 = 2.0;

/// The game's view of the matter: loose matter per pixel from the last particle copy, ground damage carried
/// between hits, and the particles the page sprays, held one tick.
#[derive(Default)]
pub(crate) struct Game {
    w: i32,
    h: i32,
    loose: Vec<u16>,
    damage: std::collections::HashMap<(i32, i32), f32>,
    pub(crate) thrown: Vec<([f32; 4], u16)>,
    /// Sprayed particles the solver refused: inside ground, off the grid, or a material it does not take.
    refused: u32,
    draws: u64,
    /// The last particle copy for probes (`game_probe.rs`): x, y in world pixels, vx, vy in m/s, material; and the
    /// tick it was asked for at.
    pub(crate) copy: Vec<f32>,
    pub(crate) copy_tick: f64,
}

impl Game {
    fn unit(&mut self) -> f32 {
        self.draws += 1;
        (random_u64(0, self.draws, 0, 64) >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Sizes the game's maps to the world, `w` by `h` pixels.
    pub fn game_world(&mut self, w: i32, h: i32) {
        self.game = Game { w, h, loose: vec![0; (w.max(0) * h.max(0)) as usize], ..Game::default() };
    }

    /// Asks for a particle copy and folds in one that has landed; once a frame keeps the loose map a few frames old.
    pub fn sense(&mut self) {
        if let Some((tick, parts, materials)) = self.live.take_particles() {
            let s = self.sim.settings.pixel_size_m;
            let g = &mut self.game;
            g.loose.fill(0);
            g.copy.clear();
            g.copy_tick = tick as f64;
            for (p, (m, _)) in parts.iter().zip(materials) {
                g.copy.extend_from_slice(&[p[0] / s, p[1] / s, p[2], p[3], f32::from(m)]);
                let (x, y) = ((p[0] / s).floor() as i32, (p[1] / s).floor() as i32);
                if x >= 0 && y >= 0 && x < g.w && y < g.h {
                    g.loose[(y * g.w + x) as usize] = m;
                }
            }
        }
        self.live.request_particles(self.ticks);
    }

    /// Per world pixel, rows from the bottom: 0 empty, 1 ground, 2 grains, 3 liquid.
    pub fn occupancy(&self) -> Vec<u8> {
        let g = &self.game;
        let mut out = vec![0u8; g.loose.len()];
        for y in 0..g.h {
            for x in 0..g.w {
                out[(y * g.w + x) as usize] = self.kind(x, y).0;
            }
        }
        out
    }

    /// Material names, families, restitution and colours as JSON, for the page's chips and its tool bar.
    pub fn materials(&self) -> String {
        let t = &self.sim.table;
        let rows: Vec<String> = (1..=t.len() as u16)
            .filter_map(|id| t.get(MaterialId(id)).map(|m| (id, m)))
            .map(|(id, m)| {
                let fam = match m.family {
                    Family::Solid => "solid",
                    Family::Liquid => "liquid",
                    Family::Granular => "granular",
                };
                let [r, g, b] = m.colour_rgb;
                format!(r#"{{"id":{id},"name":"{}","family":"{fam}","restitution":{},"rgb":[{r},{g},{b}],"impact_pa":{}}}"#, m.name, m.restitution, m.impact_pa)
            })
            .collect();
        format!("[{}]", rows.join(","))
    }

    /// How many sprayed particles the solver has refused since `game_world`.
    pub fn refused(&self) -> u32 {
        self.game.refused
    }

    /// A particle of `material` thrown from world pixel (x, y) at (vx, vy) m/s, joining with the tick after next.
    pub fn spray(&mut self, material: u16, x: f32, y: f32, vx: f32, vy: f32) {
        let (vx, vy) = clamp_speed(vx, vy);
        self.game.thrown.push(([x, y, vx, vy], material));
    }

    /// Flies a round of `mass_kg` from world pixel (x, y) at (vx, vy) m/s for `dt` seconds through the matter. Returns
    /// where it ends and its velocity, zero once stopped, then the events, six numbers each (kind, x, y in world pixels, vx, vy in m/s, material): chips knocked
    /// loose for the page to fly, and sparks.
    pub fn strike(&mut self, x: f32, y: f32, vx: f32, vy: f32, mass_kg: f32, dt: f32) -> Vec<f32> {
        let s = self.sim.settings.pixel_size_m;
        let cell_m3 = s * s * s;
        let mut speed = (vx * vx + vy * vy).sqrt();
        let mut out = vec![x, y, vx, vy];
        if !(speed.is_finite() && speed > 0.0 && mass_kg > 0.0) {
            return out;
        }
        let (mut px, mut py) = (x, y);
        let (mut dx, mut dy) = (vx / speed, vy / speed);
        let mut energy = 0.5 * mass_kg * speed * speed;
        let steps = ((speed * dt / s) * 2.0).ceil().min(4000.0) as usize;
        let (mut wet, mut last) = (0usize, (i32::MIN, i32::MIN));
        for _ in 0..steps {
            let (ox, oy) = (px, py);
            px += dx * 0.5;
            py += dy * 0.5;
            let (cx, cy) = (px.floor() as i32, py.floor() as i32);
            if cx < 0 || cy < 0 || cx >= self.game.w || cy >= self.game.h {
                break;
            }
            let (kind, m) = self.kind(cx, cy);
            if kind == 0 {
                continue;
            }
            if kind == 3 {
                energy *= (-0.5 * s / LIQUID_DECAY_M).exp();
                let was = speed;
                speed = (2.0 * energy / mass_kg).sqrt();
                if (cx, cy) != last && wet < WAKE_PX {
                    last = (cx, cy);
                    let pm = self.sim.table.get(m).map_or(1000.0, |m| m.density_kg_m3) * cell_m3;
                    wet += self.wake(cx, cy, (dx, dy), mass_kg * 2.0 * (was - speed) / pm.max(1e-6), wet == 0);
                }
                continue;
            }
            let pa = self.sim.table.get(m).map_or(0.0, |m| m.impact_pa);
            let (nx, ny) = self.normal(cx, cy, dx, dy);
            let cos_i = -(dx * nx + dy * ny);
            if kind == 1 && (pa <= 0.0 || (pa >= HARD_PA && cos_i < GLANCE_DEG.to_radians().sin())) {
                if pa <= 0.0 && cos_i > STOP_COS {
                    self.sparks(&mut out, px, py, nx, ny, 6);
                    speed = 0.0;
                    px = ox;
                    py = oy;
                    break;
                }
                let d = dx * nx + dy * ny;
                (dx, dy) = (dx - 2.0 * d * nx, dy - 2.0 * d * ny);
                let keep = self.sim.table.get(m).map_or(0.3, |m| m.restitution).max(0.2) + 0.4 * (1.0 - cos_i);
                speed *= keep.min(0.95);
                energy = 0.5 * mass_kg * speed * speed;
                self.sparks(&mut out, ox, oy, dx, dy, 3);
                if pa > 0.0 {
                    energy -= self.hit(&mut out, (cx, cy), energy, cell_m3, (nx, ny), (dx, dy));
                }
                (px, py) = (ox, oy);
                continue;
            }
            if pa <= 0.0 {
                continue;
            }
            // One pixel wide: a round bores a track its own size and buries itself, it does not dig.
            let spent = self.hit(&mut out, (cx, cy), energy, cell_m3, (nx, ny), (dx, dy));
            energy -= spent;
            if energy <= 0.0 {
                speed = 0.0;
                break;
            }
            speed = (2.0 * energy / mass_kg).sqrt();
        }
        out[0] = px;
        out[1] = py;
        out[2] = dx * speed;
        out[3] = dy * speed;
        out
    }
}

impl GpuView {
    /// Whether world pixel (x, y) holds ground (1), grains (2), liquid (3) or nothing (0), and the material.
    fn kind(&self, x: i32, y: i32) -> (u8, MaterialId) {
        let g = &self.game;
        if x < 0 || y < 0 || x >= g.w || y >= g.h {
            return (1, MaterialId(1));
        }
        let ground = self.sim.world.material_at(x, y);
        if self.sim.table.family(ground) == Some(Family::Solid) {
            return (1, ground);
        }
        let m = MaterialId(g.loose[(y * g.w + x) as usize]);
        match self.sim.table.family(m) {
            Some(Family::Granular) => (2, m),
            Some(Family::Liquid) => (3, m),
            _ => (0, m),
        }
    }

    /// The surface's outward normal at (x, y) from the matter around it, else back along the path.
    fn normal(&self, x: i32, y: i32, dx: f32, dy: f32) -> (f32, f32) {
        let (mut nx, mut ny) = (0.0f32, 0.0f32);
        for j in -2..=2 {
            for i in -2..=2 {
                if self.kind(x + i, y + j).0 == 0 {
                    nx += i as f32;
                    ny += j as f32;
                }
            }
        }
        let n = (nx * nx + ny * ny).sqrt();
        if n > 0.0 { (nx / n, ny / n) } else { (-dx, -dy) }
    }

    /// Spends up to `energy` on pixel (x, y): breaks ground or throws a grain once it has taken its `impact_pa` worth,
    /// carrying damage over otherwise. Ground breaks a grid cell at a time (`Live::cell_px`): a pixel broken alone
    /// leaves its cell solid to the grid, and the chip put there is thrown out at hundreds of m/s. Returns the energy
    /// spent.
    fn hit(&mut self, out: &mut Vec<f32>, (x, y): (i32, i32), energy: f32, cell_m3: f32, n: (f32, f32), d: (f32, f32)) -> f32 {
        let (kind, m) = self.kind(x, y);
        let Some(mat) = self.sim.table.get(m) else { return 0.0 };
        // A tick keeps only so many kick rectangles; past that the grain stays and the round spends nothing on it.
        if mat.impact_pa <= 0.0 || kind == 0 || kind == 3 || (kind == 2 && !self.live.erase_room()) {
            return 0.0;
        }
        let (qx, qy) = if kind == 1 { self.live.cell_px(x, y) } else { (x, y) };
        let pixels: Vec<(i32, i32, MaterialId)> = if kind == 1 {
            [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .map(|&(i, j)| (qx + i, qy + j))
                .filter_map(|(px, py)| match self.kind(px, py) {
                    (1, pm) if self.sim.table.get(pm).is_some_and(|t| t.impact_pa > 0.0) => Some((px, py, pm)),
                    _ => None,
                })
                .collect()
        } else {
            vec![(x, y, m)]
        };
        let cost: f32 = pixels.iter().filter_map(|p| self.sim.table.get(p.2)).map(|t| t.impact_pa * cell_m3).sum();
        let taken = self.game.damage.get(&(qx, qy)).copied().unwrap_or(0.0);
        if taken + energy < cost {
            self.game.damage.insert((qx, qy), taken + energy);
            return energy;
        }
        self.game.damage.remove(&(qx, qy));
        if kind == 2 {
            self.throw((x, y), m, cell_m3, n, d);
            return cost - taken;
        }
        // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water
        // standing over it once the rectangles merge.
        for &(px, py, _) in &pixels {
            self.sim.edit(&jp_sim::Command::Erase { rect: jp_sim::PixelRect { x0: px, y0: py, x1: px + 1, y1: py + 1 } });
        }
        self.ground(qx, qy, qx + 2, qy + 2);
        // Where what nothing breaks still makes the cell solid, the debris goes as dust rather than into it.
        let left = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|&&(i, j)| self.kind(qx + i, qy + j).0 == 1).count();
        if left < 2 {
            for &(px, py, pm) in &pixels {
                self.chip(out, (px, py), pm, n, d, cell_m3);
            }
        }
        cost - taken
    }

    /// The direction and speed a broken pixel of `m` leaves at: back out of the surface, between the normal and the
    /// round's reflection, spread by a draw, from a share of the energy that broke it.
    fn eject(&mut self, m: MaterialId, cell_m3: f32, n: (f32, f32), d: (f32, f32)) -> (f32, f32) {
        let Some(mat) = self.sim.table.get(m) else { return (0.0, 0.0) };
        let mass = mat.density_kg_m3 * cell_m3;
        let v = (2.0 * EJECT_SHARE * mat.impact_pa * cell_m3 / mass.max(1e-6)).sqrt().min(EJECT_MAX_M_S);
        let dot = d.0 * n.0 + d.1 * n.1;
        let (rx, ry) = (d.0 - 2.0 * dot * n.0, d.1 - 2.0 * dot * n.1);
        let a = (self.game.unit() - 0.5) * 1.4;
        let (bx, by) = (0.5 * rx + n.0, 0.5 * ry + n.1);
        let (ex, ey) = (bx * a.cos() - by * a.sin(), bx * a.sin() + by * a.cos());
        let e = (ex * ex + ey * ey).sqrt().max(1e-6);
        let k = v * (0.5 + 0.5 * self.game.unit()) / e;
        clamp_speed(ex * k, ey * k)
    }

    /// A grain kicked where it lies rather than taken out and thrown anew: whatever is in the pixel now flies, so no
    /// mass is lost when the loose map is a frame or two old.
    fn throw(&mut self, (x, y): (i32, i32), m: MaterialId, cell_m3: f32, n: (f32, f32), d: (f32, f32)) {
        let (vx, vy) = self.eject(m, cell_m3, n, d);
        self.live.kick(x, y, x + 1, y + 1, vx, vy);
        let g = &mut self.game;
        g.loose[(y * g.w + x) as usize] = 0;
    }

    /// The debris of broken ground pixel (x, y) joins the engine in that pixel, now empty and its cell open, and the
    /// engine flies it.
    fn chip(&mut self, out: &mut Vec<f32>, (x, y): (i32, i32), m: MaterialId, n: (f32, f32), d: (f32, f32), cell_m3: f32) {
        let Some(into) = self.sim.table.get(m).and_then(|t| t.debris.as_deref()).and_then(|d| self.sim.table.id(d)) else { return };
        let (vx, vy) = self.eject(m, cell_m3, n, d);
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        if !self.live.place_moving(cx, cy, vx, vy, into.0) {
            self.game.refused += 1;
        }
        out.extend_from_slice(&[CHIP, cx, cy, vx, vy, f32::from(into.0)]);
    }

    /// Sets the liquid in pixel (x, y) moving along the round's path (dx, dy) at `v` m/s, bounded: the wake. At entry
    /// the surface pixels beside it are thrown up and out too, the splash. Returns the pixels kicked.
    fn wake(&mut self, x: i32, y: i32, (dx, dy): (f32, f32), v: f32, entry: bool) -> usize {
        let v = v.min(SPLASH_MAX_M_S);
        let mut n = usize::from(self.live.erase_room() && self.live.kick(x, y, x + 1, y + 1, dx * v, dy * v));
        if entry {
            for (i, side) in [(-1, -1.0f32), (1, 1.0), (-2, -1.0), (2, 1.0)] {
                let (sx, sy) = (x + i, y);
                if self.kind(sx, sy).0 == 3 && self.live.erase_room() {
                    let up = SPLASH_MAX_M_S * (0.6 + 0.4 * self.game.unit());
                    let (vx, vy) = (side * up * (0.3 + 0.4 * self.game.unit()) - dx * 0.3 * up, up);
                    n += usize::from(self.live.kick(sx, sy, sx + 1, sy + 1, vx, vy));
                }
            }
        }
        n
    }

    fn sparks(&mut self, out: &mut Vec<f32>, x: f32, y: f32, dx: f32, dy: f32, n: usize) {
        for _ in 0..n {
            let a = (self.game.unit() - 0.5) * 1.6;
            let v = 4.0 + 10.0 * self.game.unit();
            out.extend_from_slice(&[SPARK, x, y, (dx * a.cos() - dy * a.sin()) * v, (dx * a.sin() + dy * a.cos()) * v, 0.0]);
        }
    }

    /// Hands the particles thrown since the last tick to the solver.
    pub(crate) fn throw_held(&mut self) {
        // Each takes the nearest free pixel at or above where it was thrown: the page flies its chips blind to one
        // another, and dozens placed in one pixel make a pressure the solve answers with hundreds of m/s.
        let mut claimed = std::collections::HashSet::new();
        let n = self.game.thrown.len().min(PLACE_PER_TICK);
        let now: Vec<_> = self.game.thrown.drain(..n).collect();
        for ([x, y, vx, vy], m) in now {
            let (px, py) = (x.floor() as i32, y.floor() as i32);
            let free = (0..PLACE_CLIMB_PX).map(|up| py + up).find(|&yy| self.kind(px, yy).0 == 0 && !claimed.contains(&(px, yy)));
            let placed = free.is_some_and(|yy| {
                claimed.insert((px, yy));
                self.live.place_moving(x, yy as f32 + (y - y.floor()), vx, vy, m)
            });
            if !placed {
                self.game.refused += 1;
            }
        }
    }
}

fn clamp_speed(vx: f32, vy: f32) -> (f32, f32) {
    let v = (vx * vx + vy * vy).sqrt();
    if !v.is_finite() {
        return (0.0, 0.0);
    }
    let k = if v > EJECT_MAX_M_S { EJECT_MAX_M_S / v } else { 1.0 };
    (vx * k, vy * k)
}
