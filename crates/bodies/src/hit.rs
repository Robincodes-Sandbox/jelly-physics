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
    /// Outward normal of the mask near the point, in the world; zero deep inside a solid run.
    pub normal: [f32; 2],
}

/// How far around a pixel the normal looks for empty mask cells, pixels (the ground's normal uses the same reach,
/// impact.rs `NORMAL_RADIUS_PX`).
const NORMAL_RADIUS_PX: i32 = 2;

impl Bodies {
    /// The body pixel at a world point, metres, with `s` the pixel size, m.
    pub fn hit_at(&self, x_m: f32, y_m: f32, s: f32) -> Option<Hit> {
        let (id, local) = self.body_at(x_m, y_m, s)?;
        let (b, p) = self.get(id)?;
        let (u, v) = ((local[0] / s).floor() as i32, (local[1] / s).floor() as i32);
        let (mut nx, mut ny) = (0.0f32, 0.0f32);
        for j in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
            for i in -NORMAL_RADIUS_PX..=NORMAL_RADIUS_PX {
                if b.mask.at(u + i, v + j) == 0 {
                    nx += i as f32;
                    ny += j as f32;
                }
            }
        }
        let n = nx.hypot(ny);
        let normal = if n > 0.0 { [(nx * p.cos - ny * p.sin) / n, (nx * p.sin + ny * p.cos) / n] } else { [0.0; 2] };
        let host = self.vehicles.iter().find(|v| v.hull == id || v.gun == Some(id) || v.stations.contains(&id)).map(|v| v.id);
        Some(Hit { id, host, material: b.mask.at(u, v), normal })
    }

    /// An impulse on body `id` at a world point, N s, applied now: its momentum changes by exactly `p_ns` and its spin
    /// by the moment about its centre of mass. False for a body that is not dynamic (a turret's fixed stand): the
    /// world takes it.
    pub fn impulse_at(&mut self, id: u32, at_m: [f32; 2], p_ns: [f32; 2]) -> bool {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return false };
        let Some(rb) = self.world.bodies.get_mut(b.handle) else { return false };
        if !rb.is_dynamic() {
            return false;
        }
        rb.apply_impulse_at_point(Vector::new(p_ns[0], p_ns[1]), Vector::new(at_m[0], at_m[1]), true);
        true
    }
}
