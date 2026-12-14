//! Swept mask support and the shared impact law, without bullet mushrooming.
use super::*;
use crate::{Cell, Kind, cell};

/// At most one first contact per half-pixel segment; cells are tested in stable mask order.
pub struct Contact {
    pub at_px: [f32; 2],
    pub arm_m: [f32; 2],
    pub cell: Cell,
    pub body: Option<jp_bodies::Hit>,
}

fn priority(kind: Kind) -> u8 {
    match kind {
        Kind::Empty => 0,
        Kind::Liquid => 1,
        Kind::Grains => 2,
        Kind::Ground => 3,
    }
}

pub fn first(m: &impl Matter, n: &Nade, p: &Projectile, advance_m: [f32; 2], turn_rad: f32) -> Option<Contact> {
    let mask = match &p.motion {
        Motion::Flight(mask) => mask,
        Motion::Coupled(id) => m.body_mask(*id)?,
    };
    let s = m.pixel_m();
    let (sin, cos) = (p.angle_rad + turn_rad).sin_cos();
    let centre = [n.x + advance_m[0] / s, n.y + advance_m[1] / s];
    let mut first: Option<Contact> = None;
    let mut sum_arm = [0.0; 2];
    let mut count = 0u32;
    for y in 0..mask.h {
        for x in 0..mask.w {
            if mask.at(x, y) == 0 {
                continue;
            }
            let r = [(x as f32 + 0.5) * s - p.mass.com_m[0] as f32, (y as f32 + 0.5) * s - p.mass.com_m[1] as f32];
            let arm_m = [cos * r[0] - sin * r[1], sin * r[0] + cos * r[1]];
            let at_px = [centre[0] + arm_m[0] / s, centre[1] + arm_m[1] / s];
            let (w, h) = m.size();
            if at_px[0] < 0.0 || at_px[1] < 0.0 || at_px[0] >= w as f32 || at_px[1] >= h as f32 {
                continue;
            }
            if m.sweep_bodies()
                && matches!(p.motion, Motion::Flight(_))
                && let Some(hit) = m.body_hit(at_px[0], at_px[1])
            {
                return Some(Contact { at_px, arm_m, cell: Cell { kind: Kind::Ground, material: hit.material }, body: Some(hit) });
            }
            let c = cell(m, at_px[0].floor() as i32, at_px[1].floor() as i32);
            if c.kind == Kind::Empty {
                continue;
            }
            if first.as_ref().is_none_or(|hit| priority(c.kind) > priority(hit.cell.kind)) {
                first = Some(Contact { at_px, arm_m, cell: c, body: None });
                sum_arm = [0.0; 2];
                count = 0;
            }
            if first.as_ref().is_some_and(|hit| hit.cell == c) {
                sum_arm[0] += arm_m[0];
                sum_arm[1] += arm_m[1];
                count += 1;
            }
        }
    }
    first.map(|mut hit| {
        hit.arm_m = sum_arm.map(|v| v / count as f32);
        hit
    })
}

/// No cell of the flying mask, its centre moved `offset_px`, lies in solid ground; cells beyond the box, where the
/// viewer has its walls as ground pixels anyway, are not tested, as in [`first`].
pub fn clear(m: &impl Matter, n: &Nade, p: &Projectile, offset_px: [f32; 2]) -> bool {
    let Motion::Flight(mask) = &p.motion else { return true };
    let s = m.pixel_m();
    let (w, h) = m.size();
    let (sin, cos) = p.angle_rad.sin_cos();
    for y in 0..mask.h {
        for x in 0..mask.w {
            if mask.at(x, y) == 0 {
                continue;
            }
            let r = [(x as f32 + 0.5) * s - p.mass.com_m[0] as f32, (y as f32 + 0.5) * s - p.mass.com_m[1] as f32];
            let at = [n.x + offset_px[0] + (cos * r[0] - sin * r[1]) / s, n.y + offset_px[1] + (sin * r[0] + cos * r[1]) / s];
            if at[0] >= 0.0 && at[1] >= 0.0 && at[0] < w as f32 && at[1] < h as f32 && cell(m, at[0].floor() as i32, at[1].floor() as i32).kind == Kind::Ground
            {
                return false;
            }
        }
    }
    true
}

/// Mask cells that a sweep step carries from open cells into anchored ground, at their current arms, with the cell faces
/// they cross. The sweep's impenetrability test is this staircase, so its residual contact is resolved against it.
pub struct Crossing {
    pub at_px: [f32; 2],
    pub arm_m: [f32; 2],
    pub normal: [f32; 2],
    pub cell: Cell,
}

pub fn crossing(m: &impl Matter, n: &Nade, p: &Projectile, advance_m: [f32; 2], turn_rad: f32) -> Option<Crossing> {
    let Motion::Flight(mask) = &p.motion else { return None };
    let s = m.pixel_m();
    let (w, h) = m.size();
    let (sin0, cos0) = p.angle_rad.sin_cos();
    let (sin1, cos1) = (p.angle_rad + turn_rad).sin_cos();
    let (mut first, mut arm, mut normal, mut count) = (None, [0.0f32; 2], [0.0f32; 2], 0u32);
    for y in 0..mask.h {
        for x in 0..mask.w {
            if mask.at(x, y) == 0 {
                continue;
            }
            let r = [(x as f32 + 0.5) * s - p.mass.com_m[0] as f32, (y as f32 + 0.5) * s - p.mass.com_m[1] as f32];
            let now = [cos0 * r[0] - sin0 * r[1], sin0 * r[0] + cos0 * r[1]];
            let end = [cos1 * r[0] - sin1 * r[1], sin1 * r[0] + cos1 * r[1]];
            let from = [n.x + now[0] / s, n.y + now[1] / s];
            let to = [n.x + (advance_m[0] + end[0]) / s, n.y + (advance_m[1] + end[1]) / s];
            if to[0] < 0.0 || to[1] < 0.0 || to[0] >= w as f32 || to[1] >= h as f32 {
                continue;
            }
            let (cx, cy) = (to[0].floor(), to[1].floor());
            let c = cell(m, cx as i32, cy as i32);
            if c.kind != Kind::Ground || cell(m, from[0].floor() as i32, from[1].floor() as i32).kind == Kind::Ground {
                continue;
            }
            let face = |v: f32, lo: f32| {
                if v >= lo + 1.0 {
                    1.0
                } else if v < lo {
                    -1.0
                } else {
                    0.0
                }
            };
            normal[0] += face(from[0], cx);
            normal[1] += face(from[1], cy);
            arm[0] += now[0];
            arm[1] += now[1];
            count += 1;
            first.get_or_insert((to, c));
        }
    }
    let (at_px, cell) = first?;
    let length = normal[0].hypot(normal[1]);
    (length > 0.0).then(|| Crossing { at_px, arm_m: arm.map(|v| v / count as f32), normal: normal.map(|v| v / length), cell })
}

/// Projected silhouette width times a circular cross-section's mean extrusion, pi d / 4.
pub fn area_m2(p: &Projectile, gun: &Gun, v: [f32; 2]) -> f32 {
    let row = gun.object.as_ref().expect("object row");
    let diameter = gun.diameter_mm * 1e-3;
    let relative = v[1].atan2(v[0]) - p.angle_rad;
    let width = diameter * relative.cos().abs() + row.length_m * relative.sin().abs();
    width * std::f32::consts::FRAC_PI_4 * diameter
}
