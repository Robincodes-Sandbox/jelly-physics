//! A machine's tyres on the ground (pixel-game-4#272, ADR 0113). The ground is pixels, so a slope is a stair of
//! one-pixel steps, and a rigid wheel meets each step's lip with a normal leaning back through the corner: at 15 cm
//! steps under a 55 cm wheel the lean is 43 degrees, and the wheel needs a friction of tan 43 = 0.94 to climb what is
//! drawn as a 10% grade. A tyre spans its own diameter of the ground and rides the line through it, not its pixels:
//! at a lip the normal is the ground's line under the wheel, from its height a radius behind the axle to its height a
//! radius ahead. A real step of many pixels is a steep line and still stops the wheel; a wall is a vertical face and
//! is not touched.

use jp_world::{FLAG_ANCHORED, World};
use rapier2d::prelude::*;

/// The top of the ground in the column at `x_m` under a wheel centred at `cy_m` of radius `r_m`: the highest ground
/// pixel from a radius above the centre down to a diameter below it, m; None, no ground there.
fn top(world: &World, s: f32, x_m: f32, cy_m: f32, r_m: f32) -> Option<f32> {
    let u = (x_m / s).floor() as i32;
    let (hi, lo) = (((cy_m + r_m) / s).floor() as i32, ((cy_m - 2.0 * r_m) / s).floor() as i32);
    (lo..=hi)
        .rev()
        .find(|v| {
            let p = world.pixel(u, *v);
            p.material.0 != 0 && p.flags & FLAG_ANCHORED != 0
        })
        .map(|v| (v + 1) as f32 * s)
}

/// At a lip under wheel collider `wheel` (the contact's first collider when `wheel_first`) of rolling radius `r_m`,
/// the contact's normal becomes the ground's line under the wheel. A contact on a face, or above the axle, is left.
pub(crate) fn ride(world: &World, s: f32, c: &mut ContactModificationContext, wheel_first: bool, r_m: f32) {
    let (wheel, ground) = if wheel_first { (c.collider1, c.collider2) } else { (c.collider2, c.collider1) };
    let (Some(w), Some(g)) = (c.colliders.get(wheel), c.colliders.get(ground)) else { return };
    if g.parent().is_some() {
        return;
    }
    // Out of the ground, toward the wheel.
    let out = if wheel_first { -*c.normal } else { *c.normal };
    if out.y <= 1e-3 || out.x.abs() <= 1e-3 {
        return;
    }
    let centre = w.translation();
    let (Some(behind), Some(ahead)) = (top(world, s, centre.x - r_m, centre.y, r_m), top(world, s, centre.x + r_m, centre.y, r_m)) else { return };
    let line = Vector::new(behind - ahead, 2.0 * r_m);
    let n = line / line.length();
    if !n.x.is_finite() || n.dot(out) <= 0.0 {
        return;
    }
    *c.normal = if wheel_first { -n } else { n };
}
