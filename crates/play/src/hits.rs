//! Rounds meet bodies (pixel-game-4#248): a round's path for the tick is marched against the rigid bodies before the
//! matter. On a body pixel of a material with a `target_resistance_pa` (steel) it bores by Poncelet's law, the
//! ground's (impact.rs `poncelet_speed`), each step through the depth of material the pixel carries, and stops inside
//! or leaves the far face with what is left (docs/plans/hits.md, the penetration law); a hit under `GLANCE_DEG` on one
//! from `HARD_PA` up glances. On any other it is turned or stopped as on ground nothing breaks (ADR 0064: a square hit
//! stops, a glancing one turns, keeping the material's restitution). Either way the body takes exactly the momentum
//! the round lost, at the point it entered (a vehicle's slice its share of it, as with its recoil), and loses no more
//! than the body can take, the impulse of two free masses meeting (`held`, ADR 0118). A round that stops leaves its
//! matter there (`Matter::body_lodge`) with what it kept (`carry`), its units then the flight's `lodged_units`.
//!
//! A piece the bore cuts loose too small and too fast for a body flies on as a fragment (`throw`, ADR 0118).
//!
//! A normal that faces along the round's path (a face it would leave by, as a chip's open side is when the round comes
//! through the body beside it) is no face it meets: such a hit is square, as one with no normal.
//!
//! A driven body (a character's puppet) takes from a round once, whatever its path: the round carries the ones it has
//! knocked (`Round::knocked`), and what it loses to them after goes to the world (pixel-game-4#316).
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
        if cx < 0 || cy < 0 || cx >= w || cy >= h {
            return None;
        }
        if m.at(cx, cy).kind != Kind::Empty && !(m.sweep_bodies() && m.body_at_px(px, py).is_some()) {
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
        // The face it meets faces it. A normal along its path is a face it would leave by: the open side of a chip
        // whose neighbour, the body the round came through, is no face (ADR 0118). Turned off that, it went back in.
        let n = if hit.normal == [0.0; 2] || dx * hit.normal[0] + dy * hit.normal[1] >= 0.0 { [-dx, -dy] } else { hit.normal };
        let cos_i = -(dx * n[0] + dy * n[1]);
        let v_in = r.v;
        let resist = props.map_or(0.0, |p| p.target_resistance_pa);
        let glances = resist >= HARD_PA && cos_i < GLANCE_DEG.to_radians().sin();
        let mut strip = Vec::new();
        let (end, v_out, stopped, bored_m, bounce) = match props {
            Some(p) if resist > 0.0 && !glances => {
                let (end, v, bored) = bore(m, r, hit.id, (px, py), (dx, dy), (p.density_kg_m3, resist), steps.saturating_sub(i), &mut strip);
                (end, [dx * v, dy * v], v == 0.0, bored, 0.0)
            }
            _ if resist <= 0.0 && cos_i > STOP_COS => ([ox, oy], [0.0; 2], true, 0.0, 0.0),
            _ => {
                let d = dx * n[0] + dy * n[1];
                let keep =
                    (props.map_or(RESTITUTION_DEFAULT, |p| p.restitution).max(RICOCHET_KEEP_MIN) + RICOCHET_GLANCE_KEEP * (1.0 - cos_i)).min(RICOCHET_KEEP_MAX);
                ([ox, oy], [(dx - 2.0 * d * n[0]) * speed * keep, (dy - 2.0 * d * n[1]) * speed * keep], false, 0.0, keep)
            }
        };
        // What the round would lose to a held body, then no more than a free one can take (`held`). A host's part is
        // joined to the rest of the host, which the point also moves, so it is not cut; a body that takes none
        // (fixed) leaves it to the world, uncut; so does a driven one (a character's puppet takes up to its room and
        // the world the rest, pixel-game-4#314): cut, the round flew on and filled the room again the next tick.
        let lose = [r.mass_kg * (v_in[0] - v_out[0]), r.mass_kg * (v_in[1] - v_out[1])];
        let driven = m.body_driven(hit.id);
        let free = hit.host.is_none() && !driven;
        let k = if free { held(m, hit.id, (px, py), r.mass_kg, v_in, lose, bounce) } else { 1.0 };
        let cut = [lose[0] * k, lose[1] * k];
        // A driven body takes from a round once. Its room is fresh each tick, and a ricochet off it can turn the round
        // back into it (off an arm's underside into the body below): met again, it filled the room a second time
        // (pixel-game-4#316). After its first take the world takes what the round loses to it, as to a fixed body's.
        let again = driven && r.knocked.contains(&hit.id);
        let taken = !again && m.body_impulse(hit.id, (px, py), cut);
        if driven && taken {
            r.knocked.push(hit.id);
        }
        let (p_ns, v_out) = if taken && k < 1.0 { (cut, [v_in[0] - cut[0] / r.mass_kg, v_in[1] - cut[1] / r.mass_kg]) } else { (lose, v_out) };
        let (holed, debris) =
            if strip.is_empty() { (0, Vec::new()) } else { m.body_damage(hit.id, &strip).map_or((0, Vec::new()), |d| (d.removed.len(), d.debris)) };
        // Stopped, its matter stays: in the last cell it holed (the step before the one it stopped in), else just
        // before the body, so it is not born inside a body it would collide with.
        let rest = if holed > 0 { (end[0] - dx / MARCH_PER_PX, end[1] - dy / MARCH_PER_PX) } else { (ox, oy) };
        let into = if stopped && r.mass_units > 0 { m.body_lodge(hit.id, rest, r.mass_units) } else { None };
        let lodged = into.map_or(0, |id| {
            carry(m, id, r.mass_kg, v_out);
            std::mem::take(&mut r.mass_units)
        });
        throw(m, &debris, out);
        let lost_j = 0.5 * r.mass_kg * (speed * speed - (v_out[0] * v_out[0] + v_out[1] * v_out[1]));
        out.glanced_j += lost_j;
        out.p_lost = [out.p_lost[0] + p_ns[0], out.p_lost[1] + p_ns[1]];
        let k = spark_count(draws, props.map_or(0.0, |p| p.sparks_per_hit), lost_j);
        sparks(&mut out.events, draws, (ox, oy), (n[0], n[1]), (k, speed), hit.material);
        // Lodged, what it kept went with its matter (`carry`): nothing is left to fly.
        let v_out = if lodged > 0 { [0.0; 2] } else { v_out };
        (r.x, r.y, r.v) = (end[0], end[1], v_out);
        out.end = [end[0], end[1], v_out[0], v_out[1]];
        return Some(Met { body: hit.id, at: [px, py], p_ns, taken, stopped, bored_m, holed, lodged });
    }
    None
}

/// The share of `lose` (N s), the momentum a round of `kg` at `v_in` m/s would lose to a held body, that body `id`
/// can take where it is met, at world pixel `at` (pixel-game-4#295, ADR 0118): no more than brings the round and the
/// point it meets to one speed along the push, times one and the restitution `bounce` (0 for a bore or a stop), the
/// impulse of a collision of two free masses, `(1 + e) u / (1/m + 1/M')`, where `u` is how fast they close and `1/M'`
/// is the point's inverse mass along the push, `share (1/M + (r x j)^2 / I)`, the body's own (`share` 1 for any body
/// not a host's part; parts, joined, are not cut). A one pixel chip met by the main gun's round notices it, which
/// before took all the round lost and left at the rigid step's speed cap. 1 where the body is unknown or has no mass,
/// or the push is nothing.
fn held(m: &impl Matter, id: u32, at: (f32, f32), kg: f32, v_in: [f32; 2], lose: [f32; 2], bounce: f32) -> f32 {
    let size = f64::from(lose[0].hypot(lose[1]));
    let Some((mass, pose)) = m.body_state(id) else { return 1.0 };
    if !(size > 0.0 && kg > 0.0 && mass.mass_kg > 0.0 && mass.inertia_kg_m2 > 0.0) {
        return 1.0;
    }
    let (s, c, sn) = (f64::from(m.pixel_m()), f64::from(pose.cos), f64::from(pose.sin));
    let (jx, jy) = (f64::from(lose[0]) / size, f64::from(lose[1]) / size);
    let com = [f64::from(pose.x_m) + mass.com_m[0] * c - mass.com_m[1] * sn, f64::from(pose.y_m) + mass.com_m[0] * sn + mass.com_m[1] * c];
    let (rx, ry) = (f64::from(at.0) * s - com[0], f64::from(at.1) * s - com[1]);
    let spin = f64::from(pose.spin_rad_s);
    let v_at = [f64::from(pose.vx_m_s) - spin * ry, f64::from(pose.vy_m_s) + spin * rx];
    let closing = ((f64::from(v_in[0]) - v_at[0]) * jx + (f64::from(v_in[1]) - v_at[1]) * jy).max(0.0);
    let arm = rx * jy - ry * jx;
    let point = f64::from(m.body_share(id)) * (1.0 / mass.mass_kg + arm * arm / mass.inertia_kg_m2);
    let most = (1.0 + f64::from(bounce.clamp(0.0, 1.0))) * closing / (1.0 / f64::from(kg) + point);
    if most.is_finite() { (most / size).min(1.0) as f32 } else { 1.0 }
}

/// Give body `id`, a round's lodged matter, what the round of `kg` kept, its momentum at `v` m/s, at its centre of
/// mass: the lodge puts it at rest, and a round a light body could not stop to rest still had this.
fn carry(m: &mut impl Matter, id: u32, kg: f32, v: [f32; 2]) {
    if v == [0.0; 2] {
        return;
    }
    let Some((mass, pose)) = m.body_state(id) else { return };
    let (cx, cy) = (mass.com_m[0] as f32, mass.com_m[1] as f32);
    let s = m.pixel_m();
    let at = ((pose.x_m + cx * pose.cos - cy * pose.sin) / s, (pose.y_m + cx * pose.sin + cy * pose.cos) / s);
    m.body_impulse(id, at, [kg * v[0], kg * v[1]]);
}

/// Of the pieces a bore cut loose, `debris` with their units, take those of fewer than `Matter::body_min_px` pixels
/// moving faster than a round is spent (`SPENT_M_S`) out of the bodies to fly on as fragments, as a burst's do (ADR
/// 0118): a struck-out pixel of a light chip leaves at a few hundred m/s, past what the rigid step holds and the
/// viewer's runaway guard allows, and a round's march is made for that. Each keeps its units, and its centre of mass
/// and velocity there; its calibre is the diameter of a disc of its pixels' area. Its spin is let go.
fn throw(m: &mut impl Matter, debris: &[(u32, u64)], out: &mut Strike) {
    let (s, most) = (m.pixel_m(), m.body_min_px() as usize);
    for &(id, units) in debris {
        let (Some((mass, pose)), Some(n)) = (m.body_state(id), m.body_mask(id).map(|k| k.pixels())) else { continue };
        if n >= most || pose.vx_m_s.hypot(pose.vy_m_s) <= SPENT_M_S || units == 0 || m.body_take(id).is_none() {
            continue;
        }
        let (cx, cy) = (mass.com_m[0] as f32, mass.com_m[1] as f32);
        out.thrown.push(Round {
            mass_units: units,
            id: 0,
            x: (pose.x_m + cx * pose.cos - cy * pose.sin) / s,
            y: (pose.y_m + cx * pose.sin + cy * pose.cos) / s,
            v: [pose.vx_m_s, pose.vy_m_s],
            mass_kg: (units as f64 * jp_bodies::KG_PER_UNIT) as f32,
            diameter_m: 2.0 * s * (n as f32 / std::f32::consts::PI).sqrt(),
            age_s: 0.0,
            wet: Default::default(),
            host: None,
            knocked: Vec::new(),
        });
    }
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
