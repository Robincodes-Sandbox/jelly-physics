//! Swept circle against the exposed faces of terrain pixels. Coordinates are pixels, impulses use SI.

use super::shape::{Outline, cross, dot};
use super::{BlobSpec, Entity, Shape, Space};
use jp_base::dmath;

#[derive(Clone, Copy)]
pub struct Surface {
    pub grip: f32,
    pub bounce: f32,
    /// Loose grains provide a footing. Moving grain loads on the other faces come from the matter solver.
    pub support_only: bool,
    pub rigid: Option<RigidSurface>,
}

/// A moving rigid outline in the terrain query, in the same units as the blob.
#[derive(Clone, Copy)]
pub struct RigidSurface {
    pub id: u32,
    pub centre_px: [f32; 2],
    pub velocity_m_s: [f32; 2],
    pub spin_rad_s: f32,
    pub inv_kg: f32,
    pub inv_kg_m2: f32,
}

pub struct Reaction {
    pub id: u32,
    pub at_px: [f32; 2],
    pub impulse_ns: [f32; 2],
}

// Cover at most half a cell before testing contact. The speed limit enforces the sweep's reach.
pub(super) const STEP_PX: f32 = 0.5;
pub(super) const MAX_STEPS: usize = 48;
pub(super) const SWEEP_REACH_PX: f32 = STEP_PX * MAX_STEPS as f32;
const CONTACTS_PER_STEP: usize = 4;
/// The one-cell shell where a particle readback can provide a supporting grain contact.
pub(super) const FOOTING_SHELL_PX: f32 = 2.0 * STEP_PX;
const SUPPORT_NUDGE_PX: f32 = 0.02;
// A floor contact has an upward normal that can carry weight, including steep slopes.
const SUPPORT_NORMAL_Y: f32 = 0.25;

pub(super) struct Terrain<'a> {
    pub radius: f32,
    shape: Shape,
    outline: Outline,
    surface: &'a dyn Fn(i32, i32) -> Option<Surface>,
}

pub(super) struct Contact {
    pub normal: [f32; 2],
    depth_px: f32,
    arm_px: [f32; 2],
    pub surface: Surface,
}

impl<'a> Terrain<'a> {
    pub fn new(spec: BlobSpec, space: Space, angle: f32, surface: &'a dyn Fn(i32, i32) -> Option<Surface>) -> Self {
        let radius = spec.radius_px(space);
        let shape = spec.shape();
        Self { radius, shape, outline: shape.outline(radius, angle), surface }
    }

    pub fn support(&self, [x, y]: [f32; 2]) -> Option<Contact> {
        self.contact([x, y - SUPPORT_NUDGE_PX]).filter(|c| c.normal[1] > SUPPORT_NORMAL_Y)
    }

    /// An edited solid can enclose the centre before the first sweep. Wait for a route out at the current pose.
    pub fn centre_blocked(&self, [x, y]: [f32; 2]) -> bool {
        (self.surface)(x.floor() as i32, y.floor() as i32).is_some_and(|s| !s.support_only)
    }

    pub fn contact(&self, [px, py]: [f32; 2]) -> Option<Contact> {
        let r = self.radius;
        let shell_sq = (r - FOOTING_SHELL_PX).max(0.0).powi(2);
        let inside_grains = (self.surface)(px.floor() as i32, py.floor() as i32).is_some_and(|s| s.support_only);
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
                let Some(surface) = (self.surface)(x, y) else { continue };
                if surface.support_only && (inside_grains || (self.surface)(x, y + 1).is_some()) {
                    continue;
                }
                let candidate = if self.shape != Shape::Circle {
                    let at = [cx + 0.5 - px, cy + 0.5 - py];
                    let allows = |axis: [f32; 2]| {
                        if surface.support_only && -axis[1] <= SUPPORT_NORMAL_Y {
                            return false;
                        }
                        // Internal edges between terrain pixels cannot supply a normal.
                        [(axis[0], true), (axis[1], false)].into_iter().all(|(worldward, horizontal)| {
                            if worldward.abs() < 0.02 {
                                return true;
                            }
                            let step = -worldward.signum() as i32;
                            let (u, v) = if horizontal { (x + step, y) } else { (x, y + step) };
                            (self.surface)(u, v).is_none()
                        })
                    };
                    let Some((axis, depth_px)) = self.outline.meeting(&Outline::PIXEL, at, allows) else { continue };
                    if surface.support_only && depth_px > FOOTING_SHELL_PX {
                        continue;
                    }
                    Contact { normal: axis.map(|v| -v), depth_px, arm_px: self.outline.support(axis), surface }
                } else if distance_sq > 0.0 {
                    if surface.support_only && (distance_sq < shell_sq || dy <= SUPPORT_NORMAL_Y * dmath::sqrt(distance_sq)) {
                        continue;
                    }
                    let distance = dmath::sqrt(distance_sq);
                    let normal = [dx / distance, dy / distance];
                    Contact { normal, depth_px: r - distance, arm_px: normal.map(|v| -r * v), surface }
                } else {
                    if surface.support_only {
                        continue;
                    }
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
                    Contact { normal, depth_px: r + d, arm_px: normal.map(|v| -r * v), surface }
                };
                if deepest.as_ref().is_none_or(|c: &Contact| candidate.depth_px > c.depth_px) {
                    deepest = Some(candidate);
                }
            }
        }
        deepest
    }

    pub fn separate(&self, e: &mut Entity, spec: BlobSpec, space: Space, room_px: &mut f32, react: &mut impl FnMut(Reaction)) {
        let bounce_min_m_s = space.gravity_m_s2 * space.dt_s;
        for _ in 0..CONTACTS_PER_STEP {
            let Some(contact) = self.contact(e.centre_px) else { break };
            let push_px = contact.depth_px.min(*room_px);
            if let Some(reaction) = e.resolve(contact, push_px, spec, space, bounce_min_m_s) {
                react(reaction);
            }
            *room_px -= push_px;
            if *room_px <= 0.0 {
                break;
            }
        }
    }
}

impl Entity {
    fn resolve(&mut self, contact: Contact, push_px: f32, spec: BlobSpec, space: Space, bounce_min_m_s: f32) -> Option<Reaction> {
        let [nx, ny] = contact.normal;
        self.centre_px[0] += push_px * nx;
        self.centre_px[1] += push_px * ny;
        let [vx, vy] = self.velocity_m_s;
        let arm = contact.arm_px.map(|x| x * space.pixel_m);
        let point_v = [vx - self.spin_rad_s * arm[1], vy + self.spin_rad_s * arm[0]];
        let at = [self.centre_px[0] + contact.arm_px[0], self.centre_px[1] + contact.arm_px[1]];
        let mass = spec.mass_kg(space);
        let (wall_v, wall_arm, wall_inverse, wall_inertia) = contact.surface.rigid.map_or(([0.0; 2], [0.0; 2], 0.0, 0.0), |wall| {
            let r = [(at[0] - wall.centre_px[0]) * space.pixel_m, (at[1] - wall.centre_px[1]) * space.pixel_m];
            let v = [wall.velocity_m_s[0] - wall.spin_rad_s * r[1], wall.velocity_m_s[1] + wall.spin_rad_s * r[0]];
            (v, r, mass * wall.inv_kg, mass * wall.inv_kg_m2)
        });
        let relative = [point_v[0] - wall_v[0], point_v[1] - wall_v[1]];
        let into = dot(relative, contact.normal);
        if into >= 0.0 {
            return None;
        }
        let restitution = if -into > bounce_min_m_s { dmath::sqrt(spec.restitution * contact.surface.bounce) } else { 0.0 };
        let t = [ny, -nx];
        let r = spec.radius_m(space);
        let inv_inertia_per_mass = 1.0 / (r * r * spec.shape().inertia_per_mr2());
        let normal_arm = cross(arm, contact.normal);
        let tangent_arm = cross(arm, t);
        let wall_n = cross(wall_arm, contact.normal);
        let wall_t = cross(wall_arm, t);
        let stiffness = 1.0 + wall_inverse;
        let normal_dv = -(1.0 + restitution) * into / (stiffness + normal_arm * normal_arm * inv_inertia_per_mass + wall_n * wall_n * wall_inertia);
        let slip = dot(relative, t) + normal_dv * (normal_arm * tangent_arm * inv_inertia_per_mass + wall_n * wall_t * wall_inertia);
        let friction = dmath::sqrt(spec.friction * contact.surface.grip) * normal_dv;
        let tangent_dv = (-slip / (stiffness + tangent_arm * tangent_arm * inv_inertia_per_mass + wall_t * wall_t * wall_inertia)).clamp(-friction, friction);
        let dv = [normal_dv * nx + tangent_dv * t[0], normal_dv * ny + tangent_dv * t[1]];
        self.velocity_m_s = [vx + dv[0], vy + dv[1]];
        self.spin_rad_s += (normal_dv * normal_arm + tangent_dv * tangent_arm) * inv_inertia_per_mass;
        self.grounded |= ny > SUPPORT_NORMAL_Y && -into <= 2.0 * bounce_min_m_s;
        // Use impact speed relative to a one-radius drop to drive the visual compression.
        let reference_m_s = dmath::sqrt(2.0 * space.gravity_m_s2 * r);
        if reference_m_s > 0.0 {
            self.compress((-into / reference_m_s).min(1.0) * spec.squash_limit, contact.normal);
        }
        contact.surface.rigid.map(|wall| Reaction { id: wall.id, at_px: at, impulse_ns: dv.map(|v| -mass * v) })
    }
}
