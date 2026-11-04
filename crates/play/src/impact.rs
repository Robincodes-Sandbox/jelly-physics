//! A projectile marched through the matter (ADR 0064): it breaks ground and throws grains by each material's
//! `impact_pa`, ricochets off what it cannot break, slows in liquid and sets it moving, and hands back the chips it
//! knocked loose. What breaks and what flies is the engine's, through [`Matter`]; this is the rule that decides it.

use crate::{Draws, Kind, Matter, cell};
use std::collections::HashMap;

mod crater;
mod muzzle;
mod push;
mod spray;
pub use spray::{FRAG, FRAGS_MAX};
pub use crater::Carved;
pub use muzzle::muzzle_blast;
use push::{Loss, Pushes, crown_share, hand_over, share};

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
const SPARKS_STOP: usize = 18;
const SPARKS_RICOCHET: usize = 8;
/// Half the cone sparks leave in, rad, and their speeds, m/s: `SPARK_MIN_M_S` plus a draw of up to `SPARK_DRAW_M_S`.
const SPARK_SPREAD_RAD: f32 = 0.8;
const SPARK_MIN_M_S: f32 = 4.0;
const SPARK_DRAW_M_S: f32 = 10.0;
/// How far the matter a round passes shares its momentum, px: the stress wave's length scale, a few calibres. The
/// round's reaction (what Poncelet's drag takes from it) is handed to the loose matter within this of its nose, by
/// (1 - d/R)^2, and the solver moves it; nothing is carved. Fitted so a rifle round's reaction does not need more than
/// [`EJECT_MAX_M_S`] of any pixel in sand; where it does, the clip is counted (`Strike::clipped_ns`).
const SHARE_RADIUS_PX: f32 = 10.0;
/// The same in liquid: the cavity is a few calibres wide, and a liquid's pressure solve spreads what it is given.
const SHARE_RADIUS_LIQUID_PX: f32 = 6.0;
/// Share of the energy a round loses that goes into the matter's outward motion (the cavity opening, the grains
/// shoved aside) as kinetic energy; the rest is plastic work, compaction and heat, which the solver's own friction and
/// viscosity take. Grains and liquid: a cavity in water carries about half in the outflow (Truscott et al. 2014).
const RADIAL_SHARE_GRAINS: f32 = 0.004;
const RADIAL_SHARE_LIQUID: f32 = 0.4;
/// Fastest the matter of one pixel is left moving by one round's impulse, m/s, grains and liquid. The liquid's is the
/// splash cap the wake always had.
const PUSH_MAX_GRAINS_M_S: f32 = EJECT_MAX_M_S;
const PUSH_MAX_LIQUID_M_S: f32 = 2.5;
/// Most pixels one round's march pushes, so a burst stays inside the tick's rectangles.
const PUSH_MAX_PX: usize = 800;
/// Calibres a round must travel in liquid before it yaws over and tumbles, and the speed it must have entered at for
/// that: a spitzer rifle round yaws in the first 12 to 30 cm of water or gel (Fackler 1988, "Wound ballistics: a
/// review of common misconceptions", JAMA 259; Fackler and Malinowski for the 5.56 mm), a pistol round at 360 m/s
/// does not. Fitted so a 5.56 mm round is spent within about a metre.
const YAW_CALIBRES: f32 = 60.0;
const TUMBLE_ENTRY_M_S: f32 = 600.0;
/// A tumbling round presents more than its nose (a 5.56 round is about four calibres long) and drags as a bluff body.
const TUMBLE_AREA: f32 = 1.5;
const CD_TUMBLE: f32 = 1.0;
/// Viscosity taken for a liquid with no row, Pa s.
const VISCOSITY_DEFAULT: f32 = 0.001;

/// Most cells the muzzle gas moves, so a burst stays inside the tick's rectangles.
const CRATER_MAX_CELLS: usize = 260;
/// Scorch, 0 to 15: struck pixels and thrown ejecta, and the rim of a crater.
pub const SCORCH_TRACK: u8 = 14;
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
/// The stretch of a round's path that ran through liquid, for the page's bubble trail (visual only): x, y where it went
/// in, x, y where it left or stopped, in world pixels, and the liquid's material.
pub const WAKE: f32 = 4.0;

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
    /// Pixels one march may push: the tick's rectangles shared among the rounds in flight, so that a shot's pellets, each
    /// seeing the same world, take the same share whatever their order (#142). Zero means [`PUSH_MAX_PX`].
    pub push_px: usize,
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
    /// Pixels of loose matter pushed, the fastest left, m/s.
    pub pushed: u32,
    pub push_vmax: f32,
    /// The momentum the round lost to the matter it passed, N s as (x, y), and what the matter was given of it: the
    /// forward part of the pushes, mass x velocity change, after the speed cap. What is missing is what the cap took
    /// and what no rectangle was left for (`unhanded_ns`).
    pub p_lost: [f32; 2],
    pub p_given: [f32; 2],
    /// The slice's part of `p_lost`: all of it in liquid, its column's share of the 3D sphere in grains (#166).
    pub p_slice: [f32; 2],
    /// The vector sum of every push after the cap, radial parts included, N s; and the forward momentum a push the
    /// tick had no rectangle for would have carried.
    pub p_net: [f32; 2],
    pub unhanded_ns: f32,
    /// Forward momentum the speed cap took off the pushes, N s, and the pixels it clipped.
    pub clipped_ns: f32,
    /// The outward kinetic energy the march was to give the matter (the radial share of what it lost), J, and what
    /// the cap took off the outward parts.
    pub radial_budget_j: f32,
    pub radial_clipped_j: f32,
    pub clipped_px: u32,
    /// Fastest push before the cap, m/s.
    pub raw_vmax: f32,
    /// Kinetic energy the pushes carry, J, against the energy the round lost to matter (`spent_j` + `wet_j`).
    pub push_j: f32,
    /// Liquid pushed back out of the entry, against the round's direction: pixels and mean speed along it, m/s.
    pub back_px: u32,
    /// The craters cut into ground, summed (#166): the 3D cavity, the slice broken out, the matter outside the slab.
    pub carved: Carved,
    /// Energy the round lost to grains that belongs to the slices either side of the plane, J (#166): the budget of a
    /// grain strike's drawn spray. And the energy it lost in a liquid's entry zone, the droplets' budget.
    pub unslab_j: f32,
    pub entry_wet_j: f32,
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

/// The coefficients a round meets in a pixel of solid `kind`: drag coefficient and the growth of its frontal area.
fn coefficients(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Grains => (CD_SOLID, GRANULAR_AREA),
        _ => (CD_SOLID, GROUND_AREA),
    }
}

/// Drag coefficient of a round in a liquid of density `rho` kg/m³ and viscosity `mu` Pa s at `speed` m/s: the
/// Schiller-Naumann sphere correlation `24/Re (1 + 0.15 Re^0.687)` up to Re 1000 (Schiller and Naumann 1935; Clift,
/// Grace and Weber 1978), re-evaluated as the round slows, times a nose factor that falls from 1 at Re 10 to
/// `CD_LIQUID / 0.44` at Re 3000 and above, so that water at rifle speed gives [`CD_LIQUID`]. Re = rho v d / mu.
pub fn liquid_cd(speed: f32, diameter_m: f32, rho: f32, mu: f32) -> f32 {
    let re = (rho * speed * diameter_m / mu.max(1e-6)).max(1e-3);
    let sphere = if re < 1000.0 { 24.0 / re * (1.0 + 0.15 * re.powf(0.687)) } else { 0.44 };
    let t = ((re.log10() - 1.0) / 2.5).clamp(0.0, 1.0);
    sphere * (1.0 - t * (1.0 - CD_LIQUID / 0.44))
}


/// A round's memory in liquid between ticks: the path it has gone in it, m, and the speed it entered at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wet {
    pub len_m: f32,
    pub entry_m_s: f32,
}


/// Flies a round of `mass_kg` and `diameter_m` from world pixel (x, y) at `v` m/s for `dt` seconds through the matter,
/// without memory of the liquid it has been in, so it never tumbles.
#[allow(clippy::too_many_arguments)]
pub fn strike(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, at: (f32, f32), v: [f32; 2], mass_kg: f32, diameter_m: f32, dt: f32) -> Strike {
    strike_wet(m, im, draws, at, v, mass_kg, diameter_m, dt, &mut Wet { len_m: 0.0, entry_m_s: -1.0 })
}

/// [`strike`], keeping in `wet` how far the round has gone in liquid and how fast it came in, so it can tumble.
#[allow(clippy::too_many_arguments)]
pub fn strike_wet(
    m: &mut impl Matter,
    im: &mut Impacts,
    draws: &mut Draws,
    (x, y): (f32, f32),
    v: [f32; 2],
    mass_kg: f32,
    diameter_m: f32,
    dt: f32,
    wet: &mut Wet,
) -> Strike {
    let s = m.pixel_m();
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
    let mut pushes = Pushes::new();
    let cap = if im.push_px == 0 { PUSH_MAX_PX } else { im.push_px.min(PUSH_MAX_PX) };
    let mut entry: Option<Entry> = None;
    let mut wet_entry: Option<((f32, f32), (f32, f32))> = None;
    let mut wet_last: Option<((f32, f32), u16)> = None;
    let mut solid_steps = 0usize;
    let mut bore: Option<crater::Bore> = None;
    let mut loose: Option<(Entry, u16)> = None;
    let mut splash: Option<(Entry, u16)> = None;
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
        if c.kind != Kind::Ground
            && let Some(b) = bore.take()
        {
            flush(m, im, draws, &mut out, &b);
        }
        match c.kind {
            Kind::Empty => continue,
            Kind::Liquid => {
                let rho = props.map_or(LIQUID_DENSITY_DEFAULT, |p| p.density_kg_m3);
                let mu = props.map_or(VISCOSITY_DEFAULT, |p| p.viscosity_pa_s);
                if wet.entry_m_s == 0.0 {
                    wet.entry_m_s = speed;
                }
                wet.len_m += dl;
                let tumbling = wet.entry_m_s >= TUMBLE_ENTRY_M_S && wet.len_m >= YAW_CALIBRES * diameter_m;
                let (cd, area) = if tumbling { (CD_TUMBLE, area0 * TUMBLE_AREA) } else { (liquid_cd(speed, diameter_m, rho, mu), area0) };
                let was = speed;
                speed = poncelet_speed(speed, dl, mass_kg, area, rho, 0.0, cd);
                let lost = 0.5 * mass_kg * (was * was - speed * speed);
                out.wet_j += lost;
                energy = 0.5 * mass_kg * speed * speed;
                if wet_entry.is_none() {
                    wet_entry = Some(((ox, oy), (dx, dy)));
                }
                if wet.len_m < SHARE_RADIUS_LIQUID_PX * s {
                    out.entry_wet_j += lost;
                    if splash.is_none() {
                        splash = Some((((ox, oy), normal(m, cx, cy, dx, dy), (dx, dy)), c.material));
                    }
                }
                wet_last = Some(((px, py), c.material));
                share(
                    m,
                    cap,
                    &mut pushes,
                    &mut out,
                    Loss {
                        at: (px, py),
                        d: (dx, dy),
                        dp: mass_kg * (was - speed),
                        de: lost,
                        radius: SHARE_RADIUS_LIQUID_PX,
                        radial_share: RADIAL_SHARE_LIQUID,
                        crown: crown_share(wet.len_m < SHARE_RADIUS_LIQUID_PX * s, was, diameter_m, rho, mu),
                        extrude: false,
                    },
                );
                if speed < SPENT_M_S {
                    break;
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
                let de = (before - energy) * 0.5;
                hit(m, im, draws, &mut out.events, (cx, cy), de, (nx, ny), (dx, dy));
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
        if entry.is_none() {
            entry = Some(((ox, oy), (nx, ny), (dx, dy)));
        }
        solid_steps += 1;
        if c.kind == Kind::Grains {
            if loose.is_none() {
                loose = Some((((ox, oy), (nx, ny), (dx, dy)), c.material));
            }
            // The round's reaction on the grains: no cell is carved, the solver moves what it is given.
            share(
                m,
                cap,
                &mut pushes,
                &mut out,
                Loss {
                    at: (px, py),
                    d: (dx, dy),
                    dp: mass_kg * (was - speed),
                    de: lost,
                    radius: SHARE_RADIUS_PX,
                    radial_share: RADIAL_SHARE_GRAINS,
                    crown: 0.0,
                    extrude: true,
                },
            );
        } else {
            let b = bore.get_or_insert_with(|| crater::Bore {
                entry: (ox, oy),
                n: (nx, ny),
                d: (dx, dy),
                energy_j: 0.0,
                pa,
                density: rho,
                material: c.material,
                tunnel: Vec::new(),
            });
            b.step((cx, cy), lost, dl, diameter_m);
        }
        if speed <= 0.0 {
            break;
        }
    }
    if let Some(b) = bore.take() {
        flush(m, im, draws, &mut out, &b);
    }
    sprays(m, draws, &mut out, loose, splash);
    out.depth_px = solid_steps as f32 / MARCH_PER_PX;
    hand_over(m, &pushes, &mut out, wet_entry);
    if let Some((at, n, _)) = entry {
        stain(m, at, STAIN_PX, SCORCH_TRACK);
        // A round that found nothing loose to push still shows where it landed.
        if out.events.is_empty() && pushes.is_empty() {
            sparks(&mut out.events, draws, at, n, SPARKS_RICOCHET);
        }
    }
    if let Some(((from, _), (to, liquid))) = wet_entry.zip(wet_last) {
        out.events.extend_from_slice(&[WAKE, from.0, from.1, to.0, to.1, f32::from(liquid)]);
    }
    out.end = [px, py, dx * speed, dy * speed];
    out
}

/// The drawn sprays of a march's grains and liquid (#166): the grains' matter outside the slab, blown out from just
/// under the surface, and the droplets thrown from a liquid's entry zone.
fn sprays(m: &impl Matter, draws: &mut Draws, out: &mut Strike, loose: Option<(Entry, u16)>, splash: Option<(Entry, u16)>) {
    if let Some(((at, n, d), material)) = loose
        && let Some(p) = m.props(material)
        && p.impact_pa > 0.0
    {
        let mass_kg = out.unslab_j / p.impact_pa * p.density_kg_m3;
        let share = if p.density_kg_m3 < spray::LIGHT_KG_M3 { spray::LIGHT_BLAST_SHARE } else { EJECT_SHARE };
        let b = spray::Budget { at, n, d, mass_kg, ke_j: share * out.unslab_j, density: p.density_kg_m3, material, kind: Kind::Grains };
        let drawn = spray::spray(&mut out.events, draws, &b);
        out.carved.drawn_kg += drawn;
        out.carved.undrawn_kg += mass_kg - drawn;
    }
    if let Some(((at, n, d), material)) = splash
        && let Some(p) = m.props(material)
    {
        let ke_j = spray::DROP_SHARE * out.entry_wet_j;
        // Mass enough for the energy at half the fastest droplet's speed; the fragment cap bounds it.
        let half = 0.5 * spray::DROP_MAX_M_S;
        let mass_kg = 2.0 * ke_j / (half * half);
        let b = spray::Budget { at, n, d, mass_kg, ke_j, density: p.density_kg_m3, material, kind: Kind::Liquid };
        spray::spray(&mut out.events, draws, &b);
    }
}

/// Cuts a run of ground's crater and adds its sums to the strike's.
fn flush(m: &mut impl Matter, im: &mut Impacts, draws: &mut Draws, out: &mut Strike, b: &crater::Bore) {
    let c = crater::carve(m, im, draws, &mut out.events, b);
    let t = &mut out.carved;
    t.cavity_kg += c.cavity_kg;
    t.slice_kg += c.slice_kg;
    t.spray_kg += c.spray_kg;
    t.depth_px = t.depth_px.max(c.depth_px);
    t.radius_px = t.radius_px.max(c.radius_px);
    t.drawn_kg += c.drawn_kg;
    t.undrawn_kg += c.undrawn_kg;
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
    let (q, pixels, cost) = if c.kind == Kind::Ground {
        let q = m.cell_of(x, y);
        let (pixels, cost) = quad(m, q);
        (q, pixels, cost)
    } else {
        ((x, y), vec![(x, y, c.material)], p.impact_pa * cell_m3)
    };
    let taken = im.damage.get(&q).copied().unwrap_or(0.0);
    if take(m, im, draws, events, q, &pixels, cost, energy, false, n, d) { cost - taken } else { energy }
}

/// The breakable ground pixels of the solver cell whose lowest, leftmost pixel is `q`, and their cost to break, J.
fn quad(m: &impl Matter, (qx, qy): (i32, i32)) -> (Vec<(i32, i32, u16)>, f32) {
    let s = m.pixel_m();
    let pixels: Vec<(i32, i32, u16)> = QUAD
        .iter()
        .map(|&(i, j)| (qx + i, qy + j))
        .filter_map(|(px, py)| {
            let q = cell(m, px, py);
            (q.kind == Kind::Ground && m.props(q.material).is_some_and(|t| t.impact_pa > 0.0)).then_some((px, py, q.material))
        })
        .collect();
    let cost = pixels.iter().filter_map(|p| m.props(p.2)).map(|t| t.impact_pa * s * s * s).sum();
    (pixels, cost)
}

/// Gives the cell at `q` `energy` J against its `cost`: breaks it once its damage reaches the cost, or at once when
/// `now`, and throws its pixels as chips; else carries the damage. True when it broke.
#[allow(clippy::too_many_arguments)]
fn take(
    m: &mut impl Matter,
    im: &mut Impacts,
    draws: &mut Draws,
    events: &mut Vec<f32>,
    (qx, qy): (i32, i32),
    pixels: &[(i32, i32, u16)],
    cost: f32,
    energy: f32,
    now: bool,
    n: (f32, f32),
    d: (f32, f32),
) -> bool {
    let taken = im.damage.get(&(qx, qy)).copied().unwrap_or(0.0);
    if taken + energy < cost && !now {
        im.damage.insert((qx, qy), taken + energy);
        return false;
    }
    im.damage.remove(&(qx, qy));
    // Ground holds no particles, so only the ground goes: an erase of the matter would also take the water standing
    // over it once the rectangles merge.
    let at: Vec<(i32, i32)> = pixels.iter().map(|&(px, py, _)| (px, py)).collect();
    m.break_cell((qx, qy), &at);
    // Where what nothing breaks still makes the cell solid, the debris goes as dust rather than into it.
    let left = QUAD.iter().filter(|&&(i, j)| cell(m, qx + i, qy + j).kind == Kind::Ground).count();
    if left < 2 {
        for &(px, py, pm) in pixels {
            chip(m, im, draws, events, (px, py), pm, n, d);
        }
    }
    true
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
