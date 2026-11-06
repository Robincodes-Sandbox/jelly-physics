//! Swept mask support and the shared impact law, without bullet mushrooming.
use super::*;
use crate::{Cell, Kind, cell};

/// At most one first contact per half-pixel segment; cells are tested in stable mask order.
pub struct Contact {
    pub at_px: [f32; 2],
    pub arm_m: [f32; 2],
    pub cell: Cell,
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
            let c = cell(m, at_px[0].floor() as i32, at_px[1].floor() as i32);
            if c.kind == Kind::Empty {
                continue;
            }
            if first.as_ref().is_none_or(|hit| priority(c.kind) > priority(hit.cell.kind)) {
                first = Some(Contact { at_px, arm_m, cell: c });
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

/// Projected silhouette width times a circular cross-section's mean extrusion, pi d / 4.
pub fn area_m2(p: &Projectile, gun: &Gun, v: [f32; 2]) -> f32 {
    let row = gun.object.as_ref().expect("object row");
    let diameter = gun.diameter_mm * 1e-3;
    let relative = v[1].atan2(v[0]) - p.angle_rad;
    let width = diameter * relative.cos().abs() + row.length_m * relative.sin().abs();
    width * std::f32::consts::FRAC_PI_4 * diameter
}
