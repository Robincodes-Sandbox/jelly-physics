//! Rounds meet bodies (pixel-game-4#248): a round's path for the tick is marched against the rigid bodies before the
//! matter. On a body pixel it is turned or stopped by the same rule as on ground nothing breaks (ADR 0064: an
//! unbreakable solid stops a square hit and turns a glancing one, keeping the material's restitution), and the body
//! takes exactly the momentum the round lost, at that point (a vehicle's slice its share of it, as with its recoil). Steel, the vehicles' material, has no `impact_pa`, so
//! nothing the guns carry bores it; a penetration law for the main gun is the plan's next step (docs/plans/hits.md).
//!
//! A round fired by a host ignores that host's bodies until it has once been clear of all of them: it leaves the
//! muzzle without striking its own barrel, and a ricochet back onto its own hull strikes it.

use crate::flight::Round;
use crate::impact::{
    MARCH_MAX, MARCH_PER_PX, RESTITUTION_DEFAULT, RICOCHET_GLANCE_KEEP, RICOCHET_KEEP_MAX, RICOCHET_KEEP_MIN, STOP_COS, Strike,
    cells::{spark_count, sparks},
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
}

/// March `r` along its velocity for `dt` against the bodies, up to the first matter it would meet (the matter march
/// takes it from there). On a body it is turned or stopped and its state set to just before the body; the tick's
/// remaining path is not flown (one tick, under a pixel's worth of time at the main gun's speed per pixel marched).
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
    for _ in 0..steps {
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
        let stopped = cos_i > STOP_COS;
        let v_out = if stopped {
            [0.0; 2]
        } else {
            let d = dx * n[0] + dy * n[1];
            let keep =
                (props.map_or(RESTITUTION_DEFAULT, |p| p.restitution).max(RICOCHET_KEEP_MIN) + RICOCHET_GLANCE_KEEP * (1.0 - cos_i)).min(RICOCHET_KEEP_MAX);
            [(dx - 2.0 * d * n[0]) * speed * keep, (dy - 2.0 * d * n[1]) * speed * keep]
        };
        let p_ns = [r.mass_kg * (v_in[0] - v_out[0]), r.mass_kg * (v_in[1] - v_out[1])];
        let taken = m.body_impulse(hit.id, (px, py), p_ns);
        let lost_j = 0.5 * r.mass_kg * (speed * speed - (v_out[0] * v_out[0] + v_out[1] * v_out[1]));
        out.glanced_j += lost_j;
        out.p_lost = [out.p_lost[0] + p_ns[0], out.p_lost[1] + p_ns[1]];
        let k = spark_count(draws, props.map_or(0.0, |p| p.sparks_per_hit), lost_j);
        sparks(&mut out.events, draws, (ox, oy), (n[0], n[1]), k, hit.material);
        (r.x, r.y, r.v) = (ox, oy, v_out);
        out.end = [ox, oy, v_out[0], v_out[1]];
        return Some(Met { body: hit.id, at: [px, py], p_ns, taken, stopped });
    }
    None
}

#[cfg(test)]
#[path = "hits_tests.rs"]
mod tests;
