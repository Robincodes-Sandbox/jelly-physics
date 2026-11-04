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
/// Solids from this `impact_pa` up are hard enough to glance a round, Pa.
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
/// Density taken for a liquid with no row, kg/m³.
const LIQUID_DENSITY_DEFAULT: f32 = 1000.0;

/// Poncelet's drag coefficient in solids and grains: the nose is blunt once it has deformed, 1 to the order the
/// literature fits (Moxnes 2016 take 0.65 for sand, Forrestal 1.0 for rock and concrete; docs/plans/weapons.md section 1).
pub const CD_SOLID: f32 = 1.0;
/// The same in liquids: a stable nose in water, 0.3 (ADR 0066, Moxnes). A rifle round then loses 1/e of its speed
/// in 1.05 m (5.56 mm) to 1.34 m (7.62), and the round stops 3 to 5 m in, the 11 ft and 15 ft the DTIC report AD0713445
/// gives as the effective travel of 5.56 and 7.62 ball (secondary source, via search).
pub const CD_LIQUID: f32 = 0.3;
/// How far the frontal area grows in loose grains (mushrooming, yaw, the plug of compacted sand it pushes): the
/// fudge on the calibre's area, fitted with `impact_pa` = 5 MPa for sand so a 7.62x51 M80 ball (9.65 g, 7.82 mm, 845
/// m/s) goes 12.6 cm into dry beach sand (126 mm by X-ray, Materials 2020 13(22):5243,
/// https://pmc.ncbi.nlm.nih.gov/articles/PMC7699796/). The same factor then gives 5.56 (4 g, 5.7 mm, 900 m/s) 10.6 cm,
/// where ADR 0066 has 10.8 cm for M855, and a 9 mm (8 g, 360 m/s) 5.4 cm: no measured 9 mm figure in sand was found,
/// so that one is the model's own, held to a band in the tests.
pub const GRANULAR_AREA: f32 = 4.5;
/// The same in solid ground (packed ground, wood, brick, concrete, rock): less growth than loose grains, more than a
/// stable nose. Fitted so a 5.56 round goes about 6 cm into concrete (impact_pa 70 MPa) and 13 cm into packed sand.
pub const GROUND_AREA: f32 = 3.0;

/// A round slower than this in liquid is spent: the march ends and the flight retires it, m/s.
pub const SPENT_M_S: f32 = 30.0;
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
/// Most pixels of liquid one round sets moving, so a burst stays inside the tick's kick rectangles.
const WAKE_PX: usize = 48;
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

/// Half-pixel steps from the entry whose energy digs the crater there: 4 px, 6 cm at the viewer's scale.
const ZONE_STEPS: usize = 8;
/// The crater's radius is `(CRATER_COUPLING E / Y)^(1/3)`, E the energy the round gave the zone, Y the material's
/// `impact_pa`. Above 1 because Y is a strength and not the work to throw a cubic metre out. Fitted at 1.5 cm a pixel:
/// a 5.56 round into sand digs a 7 px radius, a 9 mm 4.6, a buckshot pellet 3.8.
const CRATER_COUPLING: f32 = 3.5;
/// Largest crater, px, and the fewest cells a crater is worth drawing for.
const CRATER_MAX_PX: f32 = 14.0;
const CRATER_MIN_PX: f32 = 1.2;
/// Most cells one crater throws, so a burst stays inside the tick's kick rectangles.
const CRATER_MAX_CELLS: usize = 260;
/// Share of the zone's energy the ejecta carry off.
const CRATER_EJECT_SHARE: f32 = 0.05;
/// The ejecta curtain leaves this far from the surface normal, rad (45 deg), spread by a draw of up to the second.
const CURTAIN_RAD: f32 = 0.785;
const CURTAIN_SPREAD_RAD: f32 = 0.35;
/// Slowest an ejected cell leaves, m/s.
const CRATER_V_MIN_M_S: f32 = 1.0;
/// A crater at the stop point only if the round stopped this shallow, px.
const SHALLOW_PX: f32 = 12.0;
/// Scorch, 0 to 15: struck pixels and thrown ejecta, and the rim of a crater.
pub const SCORCH_TRACK: u8 = 12;
pub const SCORCH_EJECTA: u8 = 9;
pub const SCORCH_RIM: u8 = 7;
/// Radius of the stain a round leaves where it meets the matter, px.
const STAIN_PX: f32 = 1.6;
/// Pixels of a crater's rim, or a blast's burn, stained at most.
const RIM_MAX: usize = 90;
/// Dust events a crater reports to the page, at most.
const DUST_MAX: usize = 28;
/// The kinds of event a strike reports, the first of its six numbers.
pub const CHIP: f32 = 1.0;
pub const SPARK: f32 = 2.0;
/// A grain of `material` thrown by a crater or a blast: x, y, vx, vy, material.
pub const DUST: f32 = 3.0;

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
    /// Six numbers an event: kind ([`CHIP`], [`SPARK`] or [`DUST`]), x, y in world pixels, vx, vy in m/s, material.
    pub events: Vec<f32>,
    /// Energy spent on the matter a round bored through (breaking, throwing, heat), J.
    pub spent_j: f32,
    /// Energy lost to liquid, J.
    pub wet_j: f32,
    /// Energy lost at ricochets and on stopping against what nothing breaks, J.
    pub glanced_j: f32,
    /// Track in solid matter, px.
    pub depth_px: f32,
    /// Largest crater dug, px radius.
    pub crater_px: f32,
    /// Cells thrown loose, and the fastest, m/s.
    pub ejecta: u32,
    pub eject_vmax: f32,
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

    pub fn dust(&self) -> usize {
        self.events.as_chunks::<6>().0.iter().filter(|e| e[0] == DUST).count()
    }
}

/// Speed after `dl` metres of Poncelet resistance (the round's frontal area `area` m², mass `mass` kg) through
/// matter of density `rho` kg/m³ and strength `r` Pa: `m v dv/dl = -A (r + cd rho v² / 2)`, exact for constant
/// coefficients. With `a = cd rho A / m` and `b = 2 A r / m`, `v² -> (v² + b/a) e^(-a dl) - b/a`, floored at zero.
pub fn poncelet_speed(v: f32, dl: f32, mass: f32, area: f32, rho: f32, r: f32, cd: f32) -> f32 {
    let a = cd * rho * area / mass;
    let b = 2.0 * area * r / mass;
    if a <= 0.0 {
        return (v * v - b * dl).max(0.0).sqrt();
    }
    let k = b / a;
    ((v * v + k) * (-a * dl).exp() - k).max(0.0).sqrt()
}

/// Depth a round of `mass` kg and frontal area `area` m² goes at `v0` m/s before it stops, m, in closed form:
/// `D = m / (cd rho A) ln(1 + cd rho v0² / (2 r))`. Infinite with no strength (`r` = 0): the speed then only decays.
pub fn poncelet_depth_m(v0: f32, mass: f32, area: f32, rho: f32, r: f32, cd: f32) -> f32 {
    if r <= 0.0 {
        return f32::INFINITY;
    }
    mass / (cd * rho * area) * (1.0 + cd * rho * v0 * v0 / (2.0 * r)).ln()
}

/// The coefficients a round meets in a pixel of `kind`: drag coefficient and the growth of its frontal area.
fn coefficients(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Liquid => (CD_LIQUID, 1.0),
        Kind::Grains => (CD_SOLID, GRANULAR_AREA),
        _ => (CD_SOLID, GROUND_AREA),
    }
}

/// Flies a round of `mass_kg` and `diameter_m` from world pixel (x, y) at `v` m/s for `dt` seconds through the matter.
#[allow(clippy::too_many_arguments)]
pub fn strike(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, (x, y): (f32, f32), v: [f32; 2], mass_kg: f32, diameter_m: f32, dt: f32) -> Strike {
    let s = m.pixel_m();
    let cell_m3 = s * s * s;
    let mut speed = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let mut out = Strike { end: [x, y, v[0], v[1]], ..Strike::default() };
    if !(speed.is_finite() && speed > 0.0 && mass_kg > 0.0) {
        return out;
    }
    let area0 = std::f32::consts::PI * 0.25 * diameter_m * diameter_m;
    let dl = s / MARCH_PER_PX;
    let (w, h) = m.size();
    let (mut px, mut py) = (x, y);
    let (mut dx, mut dy) = (v[0] / speed, v[1] / speed);
    let mut energy = 0.5 * mass_kg * speed * speed;
    let steps = ((speed * dt / s) * MARCH_PER_PX).ceil().min(MARCH_MAX) as usize;
    let (mut wet, mut last) = (0usize, (i32::MIN, i32::MIN));
    // The track: each solid cell the round was in and the energy it gave it, and the entry the crater is dug at.
    let mut track: Vec<((i32, i32), f32)> = Vec::new();
    let mut entry: Option<Entry> = None;
    let (mut solid_steps, mut zone_e, mut total_e) = (0usize, 0.0f32, 0.0f32);
    let mut stopped = false;
    let mut t = 0.0f32;
    for _ in 0..steps {
        // The tick's time buys only so much path once the round has slowed.
        t += dl / speed;
        if t > dt {
            break;
        }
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
                let rho = props.map_or(LIQUID_DENSITY_DEFAULT, |p| p.density_kg_m3);
                let was = speed;
                speed = poncelet_speed(speed, dl, mass_kg, area0, rho, 0.0, CD_LIQUID);
                out.wet_j += 0.5 * mass_kg * (was * was - speed * speed);
                energy = 0.5 * mass_kg * speed * speed;
                if speed < SPENT_M_S {
                    break;
                }
                if (cx, cy) != last && wet < WAKE_PX {
                    last = (cx, cy);
                    let pm = rho * cell_m3;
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
                // The glance chips the surface under it: what it lost is the dent's energy.
                if entry.is_none() {
                    entry = Some(((ox, oy), (nx, ny), (dx, dy)));
                }
                zone_e += (before - energy) * 0.5;
                note(&mut track, (cx, cy), (before - energy) * 0.5);
            }
            (px, py) = (ox, oy);
            continue;
        }
        if pa <= 0.0 {
            continue;
        }
        // Poncelet resistance on the round's frontal area, grown by what the matter does to it.
        let (cd, grow) = coefficients(c.kind);
        let rho = props.map_or(LIQUID_DENSITY_DEFAULT, |p| p.density_kg_m3);
        let was = speed;
        speed = poncelet_speed(speed, dl, mass_kg, area0 * grow, rho, pa, cd);
        let lost = 0.5 * mass_kg * (was * was - speed * speed);
        energy = 0.5 * mass_kg * speed * speed;
        out.spent_j += lost;
        total_e += lost;
        if entry.is_none() {
            entry = Some(((ox, oy), (nx, ny), (dx, dy)));
        }
        if solid_steps < ZONE_STEPS {
            zone_e += lost;
        }
        solid_steps += 1;
        note(&mut track, (cx, cy), lost);
        if speed <= 0.0 {
            stopped = true;
            break;
        }
    }
    out.depth_px = solid_steps as f32 / MARCH_PER_PX;
    for ((cx, cy), de) in track {
        let (n, d) = entry.map_or(((0.0, -1.0), (dx, dy)), |e| (e.1, e.2));
        hit(m, im, draws, &mut out.events, (cx, cy), de, n, d);
    }
    if let Some((at, n, d)) = entry {
        excavate(m, draws, &mut out, at, n, d, zone_e);
        if stopped && out.depth_px <= SHALLOW_PX {
            let rest = (total_e - zone_e).max(0.0);
            excavate(m, draws, &mut out, (px, py), n, d, rest);
        }
    }
    if let Some((at, n, _)) = entry {
        stain(m, at, STAIN_PX, SCORCH_TRACK);
        // A round into a pit already dug can find nothing loose to throw; it still shows where it landed.
        if out.events.is_empty() {
            sparks(&mut out.events, draws, at, n, SPARKS_RICOCHET);
        }
    }
    out.end = [px, py, dx * speed, dy * speed];
    out
}

/// Scorch `level` on the matter, loose or ground, within `radius` px of `at`.
fn stain(m: &mut impl Matter, at: (f32, f32), radius: f32, level: u8) {
    let r = radius.ceil() as i32;
    let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
    for j in -r..=r {
        for i in -r..=r {
            if ((i * i + j * j) as f32).sqrt() <= radius
                && cell(m, cx + i, cy + j).kind != Kind::Empty
                && cell(m, cx + i, cy + j).kind != Kind::Liquid
                && m.room()
            {
                m.scorch(cx + i, cy + j, level);
            }
        }
    }
}

/// Where a round met the matter: the point, the surface normal there, the round's direction.
type Entry = ((f32, f32), (f32, f32), (f32, f32));

/// Adds `de` joules to `cell` in the track, merging with the one before it.
fn note(track: &mut Vec<((i32, i32), f32)>, cell: (i32, i32), de: f32) {
    match track.last_mut() {
        Some(t) if t.0 == cell => t.1 += de,
        _ => track.push((cell, de)),
    }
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
        m.kick_scorched(x, y, v, SCORCH_TRACK);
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

/// Digs the crater `energy` joules make at `at`: the loose cells within its radius, thrown as a curtain 45 degrees off
/// the surface normal `n` toward the side the round came from (`d` its direction), the fastest from the middle.
fn excavate(m: &mut impl Matter, draws: &mut Draws, out: &mut Strike, at: (f32, f32), n: (f32, f32), d: (f32, f32), energy: f32) {
    let s = m.pixel_m();
    let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
    let Some(pa) = (-1..=1).chain([2, -2]).flat_map(|j| (-1..=1).map(move |i| (i, j))).find_map(|(i, j)| {
        let c = cell(m, cx + i, cy + j);
        (c.kind == Kind::Grains).then(|| m.props(c.material).map_or(0.0, |p| p.impact_pa)).filter(|&p| p > 0.0)
    }) else {
        return;
    };
    let r = ((CRATER_COUPLING * energy / pa).cbrt() / s).min(CRATER_MAX_PX);
    if r < CRATER_MIN_PX {
        return;
    }
    out.crater_px = out.crater_px.max(r);
    let ri = r.ceil() as i32;
    let mut cells: Vec<(i32, i32, f32)> = Vec::new();
    for j in -ri..=ri {
        for i in -ri..=ri {
            let dist = ((i * i + j * j) as f32).sqrt();
            let c = cell(m, cx + i, cy + j);
            if dist <= r && c.kind == Kind::Grains && m.props(c.material).is_some_and(|p| p.impact_pa > 0.0) {
                cells.push((cx + i, cy + j, dist));
            }
        }
    }
    if cells.is_empty() {
        return;
    }
    cells.sort_by(|a, b| a.2.total_cmp(&b.2));
    cells.truncate(CRATER_MAX_CELLS);
    let back = -(d.0 * n.0 + d.1 * n.1);
    let (tx, ty) = (-d.0 - back * n.0, -d.1 - back * n.1);
    let tl = (tx * tx + ty * ty).sqrt();
    let share = CRATER_EJECT_SHARE * energy / cells.len() as f32;
    let dust_every = (cells.len() / DUST_MAX).max(1);
    for (k, &(x, y, dist)) in cells.iter().enumerate() {
        if !m.room() {
            break;
        }
        let c = cell(m, x, y);
        let Some(p) = m.props(c.material) else { continue };
        let mass = (p.density_kg_m3 * s * s * s).max(1e-6);
        let fall = 1.0 - 0.7 * dist / r;
        let v = (2.0 * share / mass).sqrt().min(EJECT_MAX_M_S) * fall;
        let v = v.max(CRATER_V_MIN_M_S.min(EJECT_MAX_M_S));
        let (ux, uy) = if tl > 1e-3 {
            (tx / tl, ty / tl)
        } else if draws.unit() < 0.5 {
            (n.1, -n.0)
        } else {
            (-n.1, n.0)
        };
        let a = CURTAIN_RAD + (draws.unit() - 0.5) * 2.0 * CURTAIN_SPREAD_RAD;
        let vel = clamp_speed([(n.0 * a.cos() + ux * a.sin()) * v, (n.1 * a.cos() + uy * a.sin()) * v]);
        if m.kick_scorched(x, y, vel, SCORCH_EJECTA) {
            m.vacate(x, y);
            out.ejecta += 1;
            out.eject_vmax = out.eject_vmax.max((vel[0] * vel[0] + vel[1] * vel[1]).sqrt());
            if k % dust_every == 0 && out.dust() < DUST_MAX {
                out.events.extend_from_slice(&[DUST, x as f32 + 0.5, y as f32 + 0.5, vel[0], vel[1], f32::from(c.material)]);
            }
        }
    }
    // The rim: what stands just outside the hole is singed.
    let (mut marked, rr) = (0, ri + 2);
    for j in -rr..=rr {
        for i in -rr..=rr {
            let dist = ((i * i + j * j) as f32).sqrt();
            if dist > r
                && dist <= r + 1.6
                && marked < RIM_MAX
                && cell(m, cx + i, cy + j).kind != Kind::Empty
                && cell(m, cx + i, cy + j).kind != Kind::Liquid
                && m.room()
                && m.scorch(cx + i, cy + j, SCORCH_RIM)
            {
                marked += 1;
            }
        }
    }
}

/// Gas momentum as a multiple of propellant mass times muzzle speed: the gas leaves faster than the bullet (Hornady and
/// the ballistics texts put the gas at about 1.5 times the muzzle speed; docs/plans/weapons.md section 1).
const GAS_FACTOR: f32 = 1.5;
/// How far the muzzle gas blasts loose matter, m, and the half angle of its cone, rad, from a base this many pixels wide.
const BLAST_REACH_M: f32 = 0.3;
const BLAST_CONE_RAD: f32 = 0.45;
const BLAST_BASE_PX: f32 = 2.0;
/// Pixels of loose matter behind the first the gas blows out, so a deep pile is not hollowed.
const BLAST_DEPTH_PX: f32 = 6.0;
/// Weight of the back-along-the-barrel throw against the sideways one: the gas finds its way out of the hole.
const BLAST_BACK: f32 = 0.6;
const BLAST_SIDE: f32 = 0.8;
/// Scorch of a powder burn: from `BURN_MIN` at the cone's end up by `BURN_SPAN` at the muzzle.
const BURN_MIN: f32 = 4.0;
const BURN_SPAN: f32 = 10.0;
/// Slowest throw worth making, m/s.
const BLAST_V_MIN_M_S: f32 = 0.5;

/// The propellant gas of one shot from the muzzle (x, y) along `aim` (rad from +x, y up): loose matter in a cone
/// within [`BLAST_REACH_M`] ahead, deeper than the first surface by at most [`BLAST_DEPTH_PX`], is thrown back and
/// out. The gas momentum `GAS_FACTOR propellant speed` is shared among the cells by (1 - d/reach)^2, so a muzzle
/// pressed into the pile digs the biggest hole and one a metre off touches nothing.
pub fn muzzle_blast(m: &mut impl Matter, draws: &mut Draws, (x, y): (f32, f32), aim: f32, propellant_kg: f32, speed: f32) -> Strike {
    let mut out = Strike::default();
    let s = m.pixel_m();
    let reach = BLAST_REACH_M / s;
    let (ax, ay) = (aim.cos(), aim.sin());
    let momentum = GAS_FACTOR * propellant_kg * speed;
    if !(momentum.is_finite() && momentum > 0.0) {
        return out;
    }
    // The first loose cell along the barrel's line, within reach, and the cone's base is there.
    let mut first = None;
    let mut d = 0.0f32;
    while d <= reach {
        let c = cell(m, (x + ax * d).floor() as i32, (y + ay * d).floor() as i32);
        if c.kind == Kind::Ground {
            break;
        }
        if c.kind == Kind::Grains {
            first = Some(d);
            break;
        }
        d += 0.5;
    }
    let Some(d0) = first else { return out };
    let ri = reach.ceil() as i32;
    let mut cells: Vec<(i32, i32, f32, f32, f32)> = Vec::new();
    for j in -ri..=ri {
        for i in -ri..=ri {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let (rx, ry) = (cx as f32 + 0.5 - x, cy as f32 + 0.5 - y);
            let along = rx * ax + ry * ay;
            let perp = rx * -ay + ry * ax;
            let dist = rx.hypot(ry);
            if along < 0.0 || dist > reach || along > d0 + BLAST_DEPTH_PX || perp.abs() > BLAST_BASE_PX + BLAST_CONE_RAD.tan() * along {
                continue;
            }
            let c = cell(m, cx, cy);
            if c.kind == Kind::Grains && m.props(c.material).is_some_and(|p| p.impact_pa > 0.0) {
                cells.push((cx, cy, dist, perp, along));
            }
        }
    }
    cells.sort_by(|a, b| a.2.total_cmp(&b.2));
    cells.truncate(CRATER_MAX_CELLS);
    let weights: Vec<f32> = cells.iter().map(|c| (1.0 - c.2 / reach).max(0.0).powi(2)).collect();
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return out;
    }
    let dust_every = (cells.len() / DUST_MAX).max(1);
    for (k, (&(cx, cy, _, perp, _), w)) in cells.iter().zip(&weights).enumerate() {
        if !m.room() {
            break;
        }
        let c = cell(m, cx, cy);
        let Some(p) = m.props(c.material) else { continue };
        let mass = (p.density_kg_m3 * s * s * s).max(1e-6);
        let v = (momentum * w / total / mass).min(EJECT_MAX_M_S);
        if v < BLAST_V_MIN_M_S {
            continue;
        }
        let side = if perp.abs() > 1e-3 {
            perp.signum()
        } else if draws.unit() < 0.5 {
            -1.0
        } else {
            1.0
        };
        let (ux, uy) = (-ay * side * BLAST_SIDE - ax * BLAST_BACK, ax * side * BLAST_SIDE - ay * BLAST_BACK);
        let e = ux.hypot(uy).max(1e-6);
        let jitter = 0.7 + 0.6 * draws.unit();
        let vel = clamp_speed([ux / e * v * jitter, uy / e * v * jitter]);
        if m.kick_scorched(cx, cy, vel, SCORCH_TRACK) {
            m.vacate(cx, cy);
            out.ejecta += 1;
            out.eject_vmax = out.eject_vmax.max(vel[0].hypot(vel[1]));
            out.crater_px = out.crater_px.max(((cx as f32 - x).hypot(cy as f32 - y)).min(reach));
            if k % dust_every == 0 && out.dust() < DUST_MAX {
                out.events.extend_from_slice(&[DUST, cx as f32 + 0.5, cy as f32 + 0.5, vel[0], vel[1], f32::from(c.material)]);
            }
        }
    }
    // Powder burns on what the gas touched and left standing, darker nearer the muzzle.
    let mut burnt = 0;
    for j in -ri..=ri {
        for i in -ri..=ri {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let (rx, ry) = (cx as f32 + 0.5 - x, cy as f32 + 0.5 - y);
            let (along, perp, dist) = (rx * ax + ry * ay, rx * -ay + ry * ax, rx.hypot(ry));
            if along < 0.0 || dist > reach || along > d0 + 2.0 || perp.abs() > BLAST_BASE_PX + BLAST_CONE_RAD.tan() * along || burnt >= RIM_MAX {
                continue;
            }
            if !matches!(cell(m, cx, cy).kind, Kind::Grains | Kind::Ground) || !m.room() {
                continue;
            }
            let level = (BURN_MIN + BURN_SPAN * (1.0 - dist / reach)) as u8;
            if m.scorch(cx, cy, level) {
                burnt += 1;
            }
        }
    }
    out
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
