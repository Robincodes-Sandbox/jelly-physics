//! Rounds meet bodies (pixel-game-4#248): a round's path for the tick is marched against the rigid bodies before the
//! matter. On a body pixel of a material with a `target_resistance_pa` (steel) it bores by Poncelet's law, the
//! ground's (impact.rs `poncelet_speed`), each step through the depth of material the pixel carries, and stops inside
//! or leaves the far face with what is left (docs/plans/hits.md, the penetration law); a hit under `GLANCE_DEG` on one
//! from `HARD_PA` up glances. On any other it is turned or stopped as on ground nothing breaks (ADR 0064: a square hit
//! stops, a glancing one turns, keeping the material's restitution). Either way the body takes exactly the momentum
//! the round lost, at the point it entered (a vehicle's slice its share of it, as with its recoil). A round that stops
//! leaves its matter there (`Matter::body_lodge`), its units then the flight's `lodged_units`.
//!
//! A round fired by a host ignores that host's bodies until it has once been clear of all of them: it leaves the
//! muzzle without striking its own barrel, and a ricochet back onto its own hull strikes it.

use crate::flight::Round;
use crate::impact::{
    CD_SOLID, GLANCE_DEG, GROUND_AREA, HARD_PA, MARCH_MAX, MARCH_PER_PX, RESTITUTION_DEFAULT, RICOCHET_GLANCE_KEEP, RICOCHET_KEEP_MAX, RICOCHET_KEEP_MIN,
    SPENT_M_S, STOP_COS, Strike,
    cells::{spark_count, sparks},
    poncelet_speed,
};
use crate::{Draws, Kind, Matter};

/// What a round's meeting with a body did this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub body: u32,
    /// Where, world pixels.
    pub at: [f32; 2],
    /// The momentum the round lost, m (v_in - v_out), N s: what the whole body was given.
    pub p_ns: [f32; 2],
    /// False where the body could not take it (fixed): the world did.
    pub taken: bool,
    pub stopped: bool,
    /// Metres of the body's material the round bored through (each pixel's fill of its path), 0 where it did not bore.
    pub bored_m: f32,
    /// Pixels of the body the bore struck out (pixel-game-4#259, `Matter::body_damage`), 0 where none.
    pub holed: usize,
    /// The round's units left in the body where it stopped (pixel-game-4#262, `Matter::body_lodge`), its own then 0;
    /// 0 where it went on or the shell kept none.
    pub lodged: u64,
}

/// The widest half-width of the strip a bore strikes out, pixels: a bound on the points taken per step across the
/// line, not a law (at x10 the main gun's round is under two pixels across at 1.5 cm pixels).
pub const STRIP_MAX_PX: f32 = 8.0;
/// Spacing of the points across the line, pixels: under a pixel, so every cell the strip covers has one.
const STRIP_STEP_PX: f32 = 0.5;

/// March `r` along its velocity for `dt` against the bodies, up to the first matter it would meet (the matter march
/// takes it from there). On a body it is turned, stopped or bored, and its state set to just before the body (turned),
/// where it stopped inside, or just past the far face; the tick's remaining path is not flown (one tick, under a
/// pixel's worth of time at the main gun's speed per pixel marched).
pub fn meet(m: &mut impl Matter, draws: &mut Draws, r: &mut Round, dt: f32, out: &mut Strike) -> Option<Met> {
    let s = m.pixel_m();
    let speed = r.v[0].hypot(r.v[1]);
    if !(speed.is_finite() && speed > 0.0) {
        return None;
    }
    let (dx, dy) = (r.v[0] / speed, r.v[1] / speed);
    let steps = ((speed * dt / s) * MARCH_PER_PX).ceil().min(MARCH_MAX) as usize;
    let (w, h) = m.size();
    let (mut px, mut py) = (r.x, r.y);
    for i in 0..steps {
        let (ox, oy) = (px, py);
        px += dx / MARCH_PER_PX;
        py += dy / MARCH_PER_PX;
        let (cx, cy) = (px.floor() as i32, py.floor() as i32);
        if cx < 0 || cy < 0 || cx >= w || cy >= h || m.at(cx, cy).kind != Kind::Empty {
            return None;
        }
        let Some(hit) = m.body_hit(px, py) else {
            r.host = None;
            continue;
        };
        if r.host.is_some() && hit.host == r.host {
            continue;
        }
        let props = m.props(hit.material);
        let n = if hit.normal == [0.0; 2] { [-dx, -dy] } else { hit.normal };
        let cos_i = -(dx * n[0] + dy * n[1]);
        let v_in = r.v;
        let resist = props.map_or(0.0, |p| p.target_resistance_pa);
        let glances = resist >= HARD_PA && cos_i < GLANCE_DEG.to_radians().sin();
        let mut strip = Vec::new();
        let (end, v_out, stopped, bored_m) = match props {
            Some(p) if resist > 0.0 && !glances => {
                let (end, v, bored) = bore(m, r, hit.id, (px, py), (dx, dy), (p.density_kg_m3, resist), steps.saturating_sub(i), &mut strip);
                (end, [dx * v, dy * v], v == 0.0, bored)
            }
            _ if resist <= 0.0 && cos_i > STOP_COS => ([ox, oy], [0.0; 2], true, 0.0),
            _ => {
                let d = dx * n[0] + dy * n[1];
                let keep =
                    (props.map_or(RESTITUTION_DEFAULT, |p| p.restitution).max(RICOCHET_KEEP_MIN) + RICOCHET_GLANCE_KEEP * (1.0 - cos_i)).min(RICOCHET_KEEP_MAX);
                ([ox, oy], [(dx - 2.0 * d * n[0]) * speed * keep, (dy - 2.0 * d * n[1]) * speed * keep], false, 0.0)
            }
        };
        let p_ns = [r.mass_kg * (v_in[0] - v_out[0]), r.mass_kg * (v_in[1] - v_out[1])];
        let taken = m.body_impulse(hit.id, (px, py), p_ns);
        let holed = if strip.is_empty() { 0 } else { m.body_damage(hit.id, &strip).map_or(0, |d| d.removed.len()) };
        // Stopped, its matter stays: in the last cell it holed (the step before the one it stopped in), else just
        // before the body, so it is not born inside a body it would collide with.
        let rest = if holed > 0 { (end[0] - dx / MARCH_PER_PX, end[1] - dy / MARCH_PER_PX) } else { (ox, oy) };
        let lodged = if stopped && r.mass_units > 0 && m.body_lodge(hit.id, rest, r.mass_units).is_some() { std::mem::take(&mut r.mass_units) } else { 0 };
        let lost_j = 0.5 * r.mass_kg * (speed * speed - (v_out[0] * v_out[0] + v_out[1] * v_out[1]));
        out.glanced_j += lost_j;
        out.p_lost = [out.p_lost[0] + p_ns[0], out.p_lost[1] + p_ns[1]];
        let k = spark_count(draws, props.map_or(0.0, |p| p.sparks_per_hit), lost_j);
        sparks(&mut out.events, draws, (ox, oy), (n[0], n[1]), (k, speed), hit.material);
        (r.x, r.y, r.v) = (end[0], end[1], v_out);
        out.end = [end[0], end[1], v_out[0], v_out[1]];
        return Some(Met { body: hit.id, at: [px, py], p_ns, taken, stopped, bored_m, holed, lodged });
    }
    None
}

/// Bore round `r` through body `id` from `at`, the first point of it met, along `(dx, dy)` for at most `steps` half
/// pixels: each step loses speed by Poncelet's law over the step's length times the pixel's fill (the share of its
/// cube the material's density `rho` kg/m³ accounts for, at most 1) against its strength `resist` Pa, with the ground's
/// drag coefficient and area growth. Returns where it ends (inside, where it stopped or the steps ran out; the first
/// point past the far face; or the last point before matter or the world's edge), its speed there, 0 once below
/// `SPENT_M_S`, and the material depth bored, m. Each step it goes on from adds to `strip` the world points across its
/// line out to the round's half-width (`STRIP_STEP_PX` apart and the two edges): the step it stops in adds none.
#[allow(clippy::too_many_arguments)]
fn bore(
    m: &impl Matter,
    r: &Round,
    id: u32,
    at: (f32, f32),
    (dx, dy): (f32, f32),
    (rho, resist): (f32, f32),
    steps: usize,
    strip: &mut Vec<[f32; 2]>,
) -> ([f32; 2], f32, f32) {
    let s = m.pixel_m();
    let half = (r.diameter_m / 2.0 / s).clamp(0.0, STRIP_MAX_PX);
    let across = (half / STRIP_STEP_PX).floor() as i32;
    let dl = s / MARCH_PER_PX;
    let area = std::f32::consts::FRAC_PI_4 * r.diameter_m * r.diameter_m * GROUND_AREA;
    let (w, h) = m.size();
    let (mut px, mut py) = at;
    let (mut v, mut bored) = (r.v[0].hypot(r.v[1]), 0.0f32);
    for _ in 0..steps.max(1) {
        let Some(hit) = m.body_hit(px, py).filter(|h| h.id == id) else { break };
        let fill = if rho > 0.0 { (hit.kg_m3 / rho).clamp(0.0, 1.0) } else { 1.0 };
        bored += dl * fill;
        v = poncelet_speed(v, dl * fill, r.mass_kg, area, rho, resist, CD_SOLID);
        if v < SPENT_M_S {
            return ([px, py], 0.0, bored);
        }
        strip.push([px, py]);
        for k in (1..=across).map(|k| k as f32 * STRIP_STEP_PX).filter(|&o| o < half).chain([half]) {
            strip.extend([[px - dy * k, py + dx * k], [px + dy * k, py - dx * k]]);
        }
        let (nx, ny) = (px + dx / MARCH_PER_PX, py + dy / MARCH_PER_PX);
        let (cx, cy) = (nx.floor() as i32, ny.floor() as i32);
        if cx < 0 || cy < 0 || cx >= w || cy >= h || m.at(cx, cy).kind != Kind::Empty {
            break;
        }
        (px, py) = (nx, ny);
    }
    ([px, py], v, bored)
}

#[cfg(test)]
#[path = "hits_tests/mod.rs"]
mod tests;
