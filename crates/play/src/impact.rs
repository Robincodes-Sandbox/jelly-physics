//! A projectile marched through the matter (ADR 0064): it breaks ground and throws grains by each material's
//! `impact_pa`, ricochets off what it cannot break, slows in liquid and sets it moving, and hands back the chips it
//! knocked loose. What breaks and what flies is the engine's, through [`Matter`]; this is the rule that decides it.

use crate::{Draws, Kind, Matter, cell};
use std::collections::HashMap;

/// Fastest a thrown particle leaves an impact, m/s: it rises 1.8 m, inside the demo world, and the solver takes it in
/// few substeps.
pub const EJECT_MAX_M_S: f32 = 6.0;
/// Share of the energy that breaks a pixel which goes into throwing it.
const EJECT_SHARE: f32 = 0.15;
/// Half the cone a broken pixel is thrown in, about the line between the surface normal and the reflection, rad.
const EJECT_SPREAD_RAD: f32 = 0.7;
/// Weight of the round's reflection against the surface normal in the throw's direction.
const EJECT_REFLECT: f32 = 0.5;
/// Least share of its speed a thrown pixel keeps, the draw spreading it up to the whole.
const EJECT_SPEED_MIN: f32 = 0.5;
/// A round meeting a hard solid at less than this angle to its surface glances off it, degrees.
const GLANCE_DEG: f32 = 22.0;
/// Solids from this `impact_pa` up are hard enough to glance a round, J/m³.
const HARD_PA: f32 = 30.0e6;
/// A round meeting an unbreakable solid more squarely than this (cosine to the normal) stops on it.
const STOP_COS: f32 = 0.8;
/// Least share of its speed a ricocheting round keeps, whatever the material's restitution.
const RICOCHET_KEEP_MIN: f32 = 0.2;
/// Extra share of speed kept per unit of (1 - cosine to the normal): a glancing round keeps more.
const RICOCHET_GLANCE_KEEP: f32 = 0.4;
/// Most of its speed a ricochet keeps.
const RICOCHET_KEEP_MAX: f32 = 0.95;
/// Restitution taken for a material with no row.
const RESTITUTION_DEFAULT: f32 = 0.3;
/// Distance a round loses 1/e of its energy in liquid, m: a rifle round stops in about a metre of water.
const LIQUID_DECAY_M: f32 = 0.3;
/// Density taken for a liquid with no row, kg/m³.
const LIQUID_DENSITY_DEFAULT: f32 = 1000.0;
/// Fastest a round sets liquid moving, m/s: the splash at entry and the wake along its track. A 4 g round handing its
/// momentum to 3.4 g pixels would throw them at tens of m/s; the real cavity spreads that over many more pixels.
const SPLASH_MAX_M_S: f32 = 2.5;
/// A splashed pixel rises at this share of `SPLASH_MAX_M_S`, the draw adding up to `SPLASH_UP_DRAW` more.
const SPLASH_UP_MIN: f32 = 0.6;
const SPLASH_UP_DRAW: f32 = 0.4;
/// A splashed pixel's sideways speed as a share of its rise, `SPLASH_SIDE_MIN` plus a draw of up to `SPLASH_SIDE_DRAW`.
const SPLASH_SIDE_MIN: f32 = 0.3;
const SPLASH_SIDE_DRAW: f32 = 0.4;
/// Share of the rise a splashed pixel is thrown back against the round's path.
const SPLASH_BACK: f32 = 0.3;
/// Most liquid pixels one round sets moving, so a burst stays inside the tick's kick rectangles.
const WAKE_PX: usize = 48;
/// Steps of the march per pixel of path: half a pixel each.
const MARCH_PER_PX: f32 = 2.0;
/// Most steps of one march, so no speed makes the loop long.
const MARCH_MAX: f32 = 4000.0;
/// Pixels either side the surface normal is taken over.
const NORMAL_RADIUS_PX: i32 = 2;
/// Sparks a round stopping on what nothing breaks throws, and a ricochet.
const SPARKS_STOP: usize = 6;
const SPARKS_RICOCHET: usize = 3;
/// Half the cone sparks leave in, rad, and their speeds, m/s: `SPARK_MIN_M_S` plus a draw of up to `SPARK_DRAW_M_S`.
const SPARK_SPREAD_RAD: f32 = 0.8;
const SPARK_MIN_M_S: f32 = 4.0;
const SPARK_DRAW_M_S: f32 = 10.0;
/// The kinds of event a strike reports, the first of its six numbers.
pub const CHIP: f32 = 1.0;
pub const SPARK: f32 = 2.0;

/// The impacts' memory between strikes: ground damage carried over, the particles the page sprays and the count of
/// those the solver refused.
#[derive(Default)]
pub struct Impacts {
    /// Energy taken by a solver cell (a grain's pixel, a ground cell's lowest, leftmost pixel) short of breaking it, J.
    pub damage: HashMap<(i32, i32), f32>,
    /// Sprayed particles waiting a tick: x, y in world pixels, vx, vy in m/s, and material.
    pub held: Vec<([f32; 4], u16)>,
    /// Particles the solver refused: inside ground, off the grid, or a material it does not take.
    pub refused: u32,
}

/// One march's answer: where the round ends and its velocity, zero once stopped, and what it did on the way.
#[derive(Clone, Debug, Default)]
pub struct Strike {
    pub end: [f32; 4],
    /// Six numbers an event: kind ([`CHIP`] or [`SPARK`]), x, y in world pixels, vx, vy in m/s, material.
    pub events: Vec<f32>,
    /// Energy spent on breaking and throwing, broken or carried as damage, J.
    pub spent_j: f32,
    /// Energy lost to liquid, J.
    pub wet_j: f32,
    /// Energy lost at ricochets and on stopping against what nothing breaks, J.
    pub glanced_j: f32,
}

impl Strike {
    /// End then events, as the page reads it.
    pub fn floats(&self) -> Vec<f32> {
        let mut out = self.end.to_vec();
        out.extend_from_slice(&self.events);
        out
    }

    pub fn chips(&self) -> usize {
        self.events.as_chunks::<6>().0.iter().filter(|e| e[0] == CHIP).count()
    }
}

/// Flies a round of `mass_kg` from world pixel (x, y) at `v` m/s for `dt` seconds through the matter.
pub fn strike(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, (x, y): (f32, f32), v: [f32; 2], mass_kg: f32, dt: f32) -> Strike {
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let mut speed = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let mut out = Strike { end: [x, y, v[0], v[1]], ..Strike::default() };
    if !(speed.is_finite() && speed > 0.0 && mass_kg > 0.0) {
        return out;
    }
    let (w, h) = m.size();
    let (mut px, mut py) = (x, y);
    let (mut dx, mut dy) = (v[0] / speed, v[1] / speed);
    let mut energy = 0.5 * mass_kg * speed * speed;
    let steps = ((speed * dt / s) * MARCH_PER_PX).ceil().min(MARCH_MAX) as usize;
    let (mut wet, mut last) = (0usize, (i32::MIN, i32::MIN));
    for _ in 0..steps {
        let (ox, oy) = (px, py);
        px += dx / MARCH_PER_PX;
        py += dy / MARCH_PER_PX;
        let (cx, cy) = (px.floor() as i32, py.floor() as i32);
        if cx < 0 || cy < 0 || cx >= w || cy >= h {
            break;
        }
        let c = m.at(cx, cy);
        let props = m.props(c.material);
        match c.kind {
            Kind::Empty => continue,
            Kind::Liquid => {
                let before = energy;
                energy *= (-0.5 * s / LIQUID_DECAY_M).exp();
                out.wet_j += before - energy;
                let was = speed;
                speed = (2.0 * energy / mass_kg).sqrt();
                if (cx, cy) != last && wet < WAKE_PX {
                    last = (cx, cy);
                    let pm = props.map_or(LIQUID_DENSITY_DEFAULT, |p| p.density_kg_m3) * cell_m3;
                    wet += wake(m, draws, (cx, cy), (dx, dy), mass_kg * 2.0 * (was - speed) / pm.max(1e-6), wet == 0);
                }
                continue;
            }
            Kind::Ground | Kind::Grains => {}
        }
        let pa = props.map_or(0.0, |p| p.impact_pa);
        let (nx, ny) = normal(m, cx, cy, dx, dy);
        let cos_i = -(dx * nx + dy * ny);
        if c.kind == Kind::Ground && (pa <= 0.0 || (pa >= HARD_PA && cos_i < GLANCE_DEG.to_radians().sin())) {
            if pa <= 0.0 && cos_i > STOP_COS {
                sparks(&mut out.events, draws, (px, py), (nx, ny), SPARKS_STOP);
                out.glanced_j += energy;
                speed = 0.0;
                px = ox;
                py = oy;
                break;
            }
            let d = dx * nx + dy * ny;
            (dx, dy) = (dx - 2.0 * d * nx, dy - 2.0 * d * ny);
            let keep = props.map_or(RESTITUTION_DEFAULT, |p| p.restitution).max(RICOCHET_KEEP_MIN) + RICOCHET_GLANCE_KEEP * (1.0 - cos_i);
            speed *= keep.min(RICOCHET_KEEP_MAX);
            let before = energy;
            energy = 0.5 * mass_kg * speed * speed;
            out.glanced_j += before - energy;
            sparks(&mut out.events, draws, (ox, oy), (dx, dy), SPARKS_RICOCHET);
            if pa > 0.0 {
                let spent = hit(m, im, draws, &mut out.events, (cx, cy), energy, (nx, ny), (dx, dy));
                out.spent_j += spent;
                energy -= spent;
            }
            (px, py) = (ox, oy);
            continue;
        }
        if pa <= 0.0 {
            continue;
        }
        // One pixel wide: a round bores a track its own size and buries itself, it does not dig.
        let spent = hit(m, im, draws, &mut out.events, (cx, cy), energy, (nx, ny), (dx, dy));
        out.spent_j += spent;
        energy -= spent;
        if energy <= 0.0 {
            speed = 0.0;
            break;
        }
        speed = (2.0 * energy / mass_kg).sqrt();
    }
    out.end = [px, py, dx * speed, dy * speed];
    out
}

/// The surface's outward normal at (x, y) from the empty pixels around it, else back along the path.
fn normal(m: &impl Matter, x: i32, y: i32, dx: f32, dy: f32) -> (f32, f32) {
    let (mut nx, mut ny) = (0.0f32, 0.0f32);
    for j in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
        for i in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
            if cell(m, x + i, y + j).kind == Kind::Empty {
                nx += i as f32;
                ny += j as f32;
            }
        }
    }
    let n = (nx * nx + ny * ny).sqrt();
    if n > 0.0 { (nx / n, ny / n) } else { (-dx, -dy) }
}

/// Spends up to `energy` on pixel (x, y): breaks ground or throws a grain once it has taken its `impact_pa` worth,
/// carrying damage over otherwise. Ground breaks a solver cell at a time (`Matter::cell_of`): a pixel broken alone
/// leaves its cell solid to the grid, and the chip put there is thrown out at hundreds of m/s. Returns the energy
/// spent.
#[allow(clippy::too_many_arguments)]
fn hit(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, events: &mut Vec<f32>, (x, y): (i32, i32), energy: f32, n: (f32, f32), d: (f32, f32)) -> f32 {
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let c = cell(m, x, y);
    let Some(p) = m.props(c.material) else { return 0.0 };
    // A tick keeps only so many kick rectangles; past that the grain stays and the round spends nothing on it.
    if p.impact_pa <= 0.0 || matches!(c.kind, Kind::Empty | Kind::Liquid) || (c.kind == Kind::Grains && !m.room()) {
        return 0.0;
    }
    let ground = c.kind == Kind::Ground;
    let (qx, qy) = if ground { m.cell_of(x, y) } else { (x, y) };
    let pixels: Vec<(i32, i32, u16)> = if ground {
        QUAD.iter()
            .map(|&(i, j)| (qx + i, qy + j))
            .filter_map(|(px, py)| {
                let q = cell(m, px, py);
                (q.kind == Kind::Ground && m.props(q.material).is_some_and(|t| t.impact_pa > 0.0)).then_some((px, py, q.material))
            })
            .collect()
    } else {
        vec![(x, y, c.material)]
    };
    let cost: f32 = pixels.iter().filter_map(|p| m.props(p.2)).map(|t| t.impact_pa * cell_m3).sum();
    let taken = im.damage.get(&(qx, qy)).copied().unwrap_or(0.0);
    if taken + energy < cost {
        im.damage.insert((qx, qy), taken + energy);
        return energy;
    }
    im.damage.remove(&(qx, qy));
    if !ground {
        // A grain kicked where it lies rather than taken out and thrown anew: whatever is in the pixel now flies, so
        // no mass is lost when the game's view of the loose matter is a frame or two old.
        let v = eject(m, draws, c.material, n, d);
        m.kick(x, y, v);
        m.vacate(x, y);
        return cost - taken;
    }
    // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water standing
    // over it once the rectangles merge.
    let at: Vec<(i32, i32)> = pixels.iter().map(|&(px, py, _)| (px, py)).collect();
    m.break_cell((qx, qy), &at);
    // Where what nothing breaks still makes the cell solid, the debris goes as dust rather than into it.
    let left = QUAD.iter().filter(|&&(i, j)| cell(m, qx + i, qy + j).kind == Kind::Ground).count();
    if left < 2 {
        for &(px, py, pm) in &pixels {
            chip(m, im, draws, events, (px, py), pm, n, d);
        }
    }
    cost - taken
}

/// A solver cell's pixels from its lowest, leftmost.
const QUAD: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

/// The velocity a broken pixel of `material` leaves at: back out of the surface, between the normal and the round's
/// reflection, spread by a draw, from a share of the energy that broke it.
fn eject(m: &impl Matter, draws: &mut Draws, material: u16, n: (f32, f32), d: (f32, f32)) -> [f32; 2] {
    let Some(p) = m.props(material) else { return [0.0, 0.0] };
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let mass = p.density_kg_m3 * cell_m3;
    let v = (2.0 * EJECT_SHARE * p.impact_pa * cell_m3 / mass.max(1e-6)).sqrt().min(EJECT_MAX_M_S);
    let dot = d.0 * n.0 + d.1 * n.1;
    let (rx, ry) = (d.0 - 2.0 * dot * n.0, d.1 - 2.0 * dot * n.1);
    let a = (draws.unit() - 0.5) * 2.0 * EJECT_SPREAD_RAD;
    let (bx, by) = (EJECT_REFLECT * rx + n.0, EJECT_REFLECT * ry + n.1);
    let (ex, ey) = (bx * a.cos() - by * a.sin(), bx * a.sin() + by * a.cos());
    let e = (ex * ex + ey * ey).sqrt().max(1e-6);
    let k = v * (EJECT_SPEED_MIN + (1.0 - EJECT_SPEED_MIN) * draws.unit()) / e;
    clamp_speed([ex * k, ey * k])
}

/// The debris of broken ground pixel (x, y) joins the engine in that pixel, now empty and its cell open, and the
/// engine flies it.
#[allow(clippy::too_many_arguments)]
fn chip(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, events: &mut Vec<f32>, (x, y): (i32, i32), material: u16, n: (f32, f32), d: (f32, f32)) {
    let Some(into) = m.props(material).and_then(|p| p.debris) else { return };
    let v = eject(m, draws, material, n, d);
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    if !m.place(cx, cy, v, into) {
        im.refused += 1;
    }
    events.extend_from_slice(&[CHIP, cx, cy, v[0], v[1], f32::from(into)]);
}

/// Sets the liquid in pixel (x, y) moving along the round's path (dx, dy) at `v` m/s, bounded: the wake. At entry the
/// surface pixels beside it are thrown up and out too, the splash. Returns the pixels kicked.
fn wake(m: &mut impl Matter, draws: &mut Draws, (x, y): (i32, i32), (dx, dy): (f32, f32), v: f32, entry: bool) -> usize {
    let v = v.min(SPLASH_MAX_M_S);
    let mut n = usize::from(m.room() && m.kick(x, y, [dx * v, dy * v]));
    if entry {
        for (i, side) in [(-1, -1.0f32), (1, 1.0), (-2, -1.0), (2, 1.0)] {
            let (sx, sy) = (x + i, y);
            if cell(m, sx, sy).kind == Kind::Liquid && m.room() {
                let up = SPLASH_MAX_M_S * (SPLASH_UP_MIN + SPLASH_UP_DRAW * draws.unit());
                let vx = side * up * (SPLASH_SIDE_MIN + SPLASH_SIDE_DRAW * draws.unit()) - dx * SPLASH_BACK * up;
                n += usize::from(m.kick(sx, sy, [vx, up]));
            }
        }
    }
    n
}

fn sparks(events: &mut Vec<f32>, draws: &mut Draws, (x, y): (f32, f32), (dx, dy): (f32, f32), n: usize) {
    for _ in 0..n {
        let a = (draws.unit() - 0.5) * 2.0 * SPARK_SPREAD_RAD;
        let v = SPARK_MIN_M_S + SPARK_DRAW_M_S * draws.unit();
        events.extend_from_slice(&[SPARK, x, y, (dx * a.cos() - dy * a.sin()) * v, (dx * a.sin() + dy * a.cos()) * v, 0.0]);
    }
}

/// `v` with its speed no more than [`EJECT_MAX_M_S`], zero if not finite.
pub fn clamp_speed(v: [f32; 2]) -> [f32; 2] {
    let s = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if !s.is_finite() {
        return [0.0, 0.0];
    }
    let k = if s > EJECT_MAX_M_S { EJECT_MAX_M_S / s } else { 1.0 };
    [v[0] * k, v[1] * k]
}
