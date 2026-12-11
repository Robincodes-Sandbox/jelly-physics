//! Swept circle against the exposed faces of terrain pixels. Coordinates are pixels, impulses use SI.

use super::{BlobSpec, Entity, Space};
use jp_base::dmath;

// Cover at most half a cell before testing contact. The speed limit enforces the sweep's reach.
const STEP_PX: f32 = 0.5;
const MAX_STEPS: usize = 48;
pub(super) const SWEEP_REACH_PX: f32 = STEP_PX * MAX_STEPS as f32;
const CONTACTS_PER_STEP: usize = 4;
const SUPPORT_NUDGE_PX: f32 = 0.02;
// A floor contact has an upward normal that can carry weight, including steep slopes.
const SUPPORT_NORMAL_Y: f32 = 0.25;
// Solid disk: I / (m r²).
pub(super) const INERTIA_RATIO: f32 = 0.5;

pub(super) struct Terrain<'a> {
    pub radius: f32,
    surface: &'a dyn Fn(i32, i32) -> Option<f32>,
}

pub(super) struct Contact {
    normal: [f32; 2],
    depth_px: f32,
    friction: f32,
}

impl<'a> Terrain<'a> {
    pub fn new(radius: f32, surface: &'a dyn Fn(i32, i32) -> Option<f32>) -> Self {
        Self { radius, surface }
    }

    pub fn has_support(&self, [x, y]: [f32; 2]) -> bool {
        self.contact([x, y - SUPPORT_NUDGE_PX]).is_some_and(|c| c.normal[1] > SUPPORT_NORMAL_Y)
    }

    pub fn contact(&self, [px, py]: [f32; 2]) -> Option<Contact> {
        let r = self.radius;
        let mut deepest = None;
        for y in (py - r).floor() as i32..=(py + r).floor() as i32 {
            for x in (px - r).floor() as i32..=(px + r).floor() as i32 {
                let (cx, cy) = (x as f32, y as f32);
                let dx = px - px.clamp(cx, cx + 1.0);
                let dy = py - py.clamp(cy, cy + 1.0);
                let distance_sq = dx * dx + dy * dy;
                if distance_sq >= r * r {
                    continue;
                }
                let Some(friction) = (self.surface)(x, y) else { continue };
                let candidate = if distance_sq > 0.0 {
                    let distance = dmath::sqrt(distance_sq);
                    Contact { normal: [dx / distance, dy / distance], depth_px: r - distance, friction }
                } else {
                    // Terrain may be painted directly over a creature between ticks.
                    let faces = [
                        (px - cx, [-1.0, 0.0], (x - 1, y)),
                        (cx + 1.0 - px, [1.0, 0.0], (x + 1, y)),
                        (py - cy, [0.0, -1.0], (x, y - 1)),
                        (cy + 1.0 - py, [0.0, 1.0], (x, y + 1)),
                    ];
                    let Some((d, normal, _)) = faces.into_iter().filter(|(_, _, (x, y))| (self.surface)(*x, *y).is_none()).min_by(|a, b| a.0.total_cmp(&b.0))
                    else {
                        continue;
                    };
                    Contact { normal, depth_px: r + d, friction }
                };
                if deepest.as_ref().is_none_or(|c: &Contact| candidate.depth_px > c.depth_px) {
                    deepest = Some(candidate);
                }
            }
        }
        deepest
    }

    pub fn advance(&self, e: &mut Entity, spec: BlobSpec, space: Space) {
        let dt = space.dt_s;
        let steps = ((e.velocity_m_s[0].hypot(e.velocity_m_s[1]) * dt / space.pixel_m / STEP_PX).ceil() as usize).clamp(1, MAX_STEPS);
        let step_px_s_m = dt / (steps as f32 * space.pixel_m);
        let bounce_min_m_s = space.gravity_m_s2 * dt;
        e.grounded = false;
        for _ in 0..steps {
            for (p, v) in e.centre_px.iter_mut().zip(e.velocity_m_s) {
                *p += v * step_px_s_m;
            }
            for _ in 0..CONTACTS_PER_STEP {
                let Some(contact) = self.contact(e.centre_px) else { break };
                e.resolve(contact, spec, space, bounce_min_m_s);
            }
        }
        e.grounded |= e.velocity_m_s[1] <= 0.0 && self.has_support(e.centre_px);
        if e.grounded {
            let drag = dmath::exp(-spec.rolling_drag_per_s * dt);
            e.velocity_m_s[0] *= drag;
            e.spin_rad_s *= drag;
        }
    }
}

impl Entity {
    fn resolve(&mut self, contact: Contact, spec: BlobSpec, space: Space, bounce_min_m_s: f32) {
        let [nx, ny] = contact.normal;
        self.centre_px[0] += contact.depth_px * nx;
        self.centre_px[1] += contact.depth_px * ny;
        let [vx, vy] = self.velocity_m_s;
        let into = vx * nx + vy * ny;
        if into >= 0.0 {
            return;
        }
        let restitution = if -into > bounce_min_m_s { spec.restitution } else { 0.0 };
        let normal_dv = -(1.0 + restitution) * into;
        let t = [ny, -nx];
        let r = spec.radius_m(space);
        let slip = vx * t[0] + vy * t[1] + self.spin_rad_s * r;
        let friction = dmath::sqrt(spec.friction * contact.friction) * normal_dv;
        let tangent_dv = (-slip / (1.0 + 1.0 / INERTIA_RATIO)).clamp(-friction, friction);
        self.velocity_m_s = [vx + normal_dv * nx + tangent_dv * t[0], vy + normal_dv * ny + tangent_dv * t[1]];
        self.spin_rad_s += tangent_dv / (INERTIA_RATIO * r);
        self.grounded |= ny > SUPPORT_NORMAL_Y && -into <= 2.0 * bounce_min_m_s;
        // Use impact speed relative to a one-radius drop to drive the visual compression.
        let reference_m_s = dmath::sqrt(2.0 * space.gravity_m_s2 * r);
        if reference_m_s > 0.0 {
            self.compress((-into / reference_m_s).min(1.0) * spec.squash_limit, contact.normal);
        }
    }
}
