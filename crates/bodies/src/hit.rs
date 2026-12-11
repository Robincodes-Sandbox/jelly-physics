//! What a shot meets among the bodies, and the impulse it hands them (pixel-game-4#248).

use crate::Bodies;
use rapier2d::prelude::*;

/// A body pixel a shot is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub id: u32,
    /// The vehicle the body belongs to (its hull, gun or a station), if any.
    pub host: Option<u32>,
    /// The mask's material at the point.
    pub material: u16,
    /// Outward normal of the face near the point, in the world, from the cells around it that hold nothing: neither
    /// this mask, another body nor the world's matter (a foot standing on the ground has no face under it,
    /// pixel-game-4#261); zero deep inside a solid run.
    pub normal: [f32; 2],
    /// The mass the pixel carries over its cube, kg/m³: its represented units over s³, or for a mask without them the
    /// body's mass over its pixels (a vehicle part's slice is given its mass, not drawn full; vehicle.rs).
    pub kg_m3: f32,
}

/// How far around a pixel the normal looks for empty mask cells, pixels (the ground's normal uses the same reach,
/// impact.rs `NORMAL_RADIUS_PX`).
const NORMAL_RADIUS_PX: i32 = 2;

impl Bodies {
    /// The body pixel at a world point, metres, with `s` the pixel size, m. `matter(x_m, y_m)` says whether the world
    /// holds matter at a point (the shell's ground and loose matter; outside the world counts as matter, as it does
    /// for a round): a mask cell that is empty there is no face for the normal, nor is one another body fills.
    pub fn hit_at(&self, x_m: f32, y_m: f32, s: f32, matter: impl Fn(f32, f32) -> bool) -> Option<Hit> {
        let (id, local) = self.body_at(x_m, y_m, s)?;
        let (b, p) = self.get(id)?;
        let (u, v) = ((local[0] / s).floor() as i32, (local[1] / s).floor() as i32);
        let (mut nx, mut ny) = (0.0f32, 0.0f32);
        for j in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
            for i in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
                if b.mask.at(u + i, v + j) != 0 {
                    continue;
                }
                let (lx, ly) = ((u + i) as f32 * s + s / 2.0, (v + j) as f32 * s + s / 2.0);
                let (wx, wy) = (p.x_m + p.cos * lx - p.sin * ly, p.y_m + p.sin * lx + p.cos * ly);
                if matter(wx, wy) || self.other_at(id, wx, wy, s) {
                    continue;
                }
                nx += i as f32;
                ny += j as f32;
            }
        }
        let n = nx.hypot(ny);
        let normal = if n > 0.0 { [(nx * p.cos - ny * p.sin) / n, (nx * p.sin + ny * p.cos) / n] } else { [0.0; 2] };
        let host = self.host_of(id);
        let cube = f64::from(s).powi(3);
        let kg = b.mask.units.as_ref().map_or_else(
            || b.mass.mass_kg / b.mask.pixels().max(1) as f64,
            |units| units.get((v * b.mask.w + u) as usize).map_or(0.0, |n| *n as f64 * crate::KG_PER_UNIT),
        );
        Some(Hit { id, host, material: b.mask.at(u, v), normal, kg_m3: (kg / cube) as f32 })
    }

    /// An impulse on body `id` at a world point, N s, applied now: the whole of what struck the whole object. A part of
    /// a vehicle takes the slice's share of it, as its mass and its recoil do (vehicle.rs), so the motion is the full
    /// vehicle's; any other body is its own slice and takes all of it. Its spin changes by the moment about its centre
    /// of mass. Returns the share taken, or `None` for a body that is not dynamic (a turret's fixed stand): the world
    /// takes it.
    pub fn impulse_at(&mut self, id: u32, at_m: [f32; 2], p_ns: [f32; 2]) -> Option<f32> {
        self.apply_impulse(id, at_m, p_ns, None).map(|(share, _)| share)
    }

    /// Applies the share of an impulse that keeps translation plus rotation at the mask's edge within the given
    /// speed. Returns the fraction taken, so a blast can account for the momentum actually transferred.
    pub fn impulse_at_bounded(&mut self, id: u32, at_m: [f32; 2], p_ns: [f32; 2], pixel_m: f32, limit_m_s: f32) -> f32 {
        self.apply_impulse(id, at_m, p_ns, Some((pixel_m, limit_m_s))).map_or(0.0, |(_, fraction)| fraction)
    }

    fn apply_impulse(&mut self, id: u32, at_m: [f32; 2], p_ns: [f32; 2], bound: Option<(f32, f32)>) -> Option<(f32, f32)> {
        if let Some(taken) = self.puppet_impulse(id, p_ns) {
            return taken.map(|share| (share, 1.0));
        }
        let share = self.share_of(id);
        let b = self.bodies.iter().find(|b| b.id == id)?;
        let rb = self.world.bodies.get_mut(b.handle)?;
        if !rb.is_dynamic() {
            return None;
        }

        let mut impulse = Vector::new(p_ns[0] * share, p_ns[1] * share);
        let point = Vector::new(at_m[0], at_m[1]);
        let mut fraction = 1.0;
        if let Some((pixel_m, limit_m_s)) = bound {
            let span_m = b.mask.w.max(b.mask.h) as f32 * pixel_m;
            let v = rb.linvel();
            let spin = rb.angvel();
            let arm = point - rb.center_of_mass();
            let torque = arm.x * impulse.y - arm.y * impulse.x;
            let dv = impulse / b.mass.mass_kg as f32;
            let dw = torque / b.mass.inertia_kg_m2 as f32;
            let before = v.length() + span_m * spin.abs();
            let after = (v + dv).length() + span_m * (spin + dw).abs();
            if !before.is_finite() || !after.is_finite() {
                return None;
            }
            if after > limit_m_s && after > before {
                // The speed bound is convex along the impulse, so interpolation is safe for off-centre hits too.
                fraction = ((limit_m_s - before) / (after - before)).max(0.0);
                impulse *= fraction;
            }
        }
        if fraction > 0.0 {
            rb.apply_impulse_at_point(impulse, point, true);
        }
        Some((share, fraction))
    }

    /// Whether a body other than `id` has a pixel at a world point, metres.
    fn other_at(&self, id: u32, x_m: f32, y_m: f32, s: f32) -> bool {
        self.iter().any(|(b, p)| {
            if b.id == id || !self.mask_visible(b.id) {
                return false;
            }
            let (dx, dy) = (x_m - p.x_m, y_m - p.y_m);
            let (lx, ly) = (dx * p.cos + dy * p.sin, -dx * p.sin + dy * p.cos);
            b.mask.at((lx / s).floor() as i32, (ly / s).floor() as i32) != 0
        })
    }

    /// The vehicle body `id` is a part of (its hull, gun or a station), if any.
    pub fn host_of(&self, id: u32) -> Option<u32> {
        self.vehicles.iter().find(|v| v.hull == id || v.gun == Some(id) || v.stations.contains(&id)).map(|v| v.id)
    }

    /// The share of a whole object body `id` carries: its vehicle's slice share, or 1.
    pub fn share_of(&self, id: u32) -> f32 {
        self.host_of(id).and_then(|h| self.vehicles.iter().find(|v| v.id == h)).map_or(1.0, |v| v.share as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Launch, Mask, Settings, Table};

    #[test]
    fn large_off_centre_impulse_stays_inside_the_body_speed_limit() {
        let table = Table::builtin().unwrap();
        let settings = Settings { pixel_size_m: 0.005, ..Settings::builtin().unwrap() };
        let s = settings.pixel_size_m;
        let wood = table.id("wood").unwrap();
        let mask = Mask::filled(3, 30, wood, |_, _| 0);
        let mut bodies = Bodies::default();
        let id = bodies.add(&table, &settings, mask, 1.0, 1.0, Launch::default()).unwrap();
        let limit = 24.0;
        let first = bodies.impulse_at_bounded(id, [1.0, 1.0], [100.0, 0.0], s, limit);
        assert!(first > 0.0 && first < 1.0);
        let (_, pose) = bodies.get(id).unwrap();
        let speed = pose.vx_m_s.hypot(pose.vy_m_s) + pose.spin_rad_s.abs() * 30.0 * s;
        assert!((speed - limit).abs() < 1e-4, "speed including spin was {speed}");
        let opposite = bodies.impulse_at_bounded(id, [1.0, 1.0], [-50.0 * first, 0.0], s, limit);
        assert_eq!(opposite, 1.0);
    }
}
