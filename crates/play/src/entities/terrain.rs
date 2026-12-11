//! Swept circle against the exposed faces of terrain pixels. Coordinates are pixels, impulses use SI.

use super::{BlobSpec, Entity, Space};
use jp_base::dmath;

#[derive(Clone, Copy)]
pub struct Surface {
    pub grip: f32,
    pub bounce: f32,
    /// Loose grains provide a footing. Moving grain loads on the other faces come from the matter solver.
    pub support_only: bool,
}

// Cover at most half a cell before testing contact. The speed limit enforces the sweep's reach.
pub(super) const STEP_PX: f32 = 0.5;
pub(super) const MAX_STEPS: usize = 48;
pub(super) const SWEEP_REACH_PX: f32 = STEP_PX * MAX_STEPS as f32;
const CONTACTS_PER_STEP: usize = 4;
const SUPPORT_NUDGE_PX: f32 = 0.02;
// A floor contact has an upward normal that can carry weight, including steep slopes.
const SUPPORT_NORMAL_Y: f32 = 0.25;
// Solid disk: I / (m r²).
pub(super) const INERTIA_RATIO: f32 = 0.5;

pub(super) struct Terrain<'a> {
    pub radius: f32,
    surface: &'a dyn Fn(i32, i32) -> Option<Surface>,
}

pub(super) struct Contact {
    pub normal: [f32; 2],
    depth_px: f32,
    pub surface: Surface,
}

impl<'a> Terrain<'a> {
    pub fn new(radius: f32, surface: &'a dyn Fn(i32, i32) -> Option<Surface>) -> Self {
        Self { radius, surface }
    }

    pub fn support(&self, [x, y]: [f32; 2]) -> Option<Contact> {
        self.contact([x, y - SUPPORT_NUDGE_PX]).filter(|c| c.normal[1] > SUPPORT_NORMAL_Y)
    }

    /// Instantaneous terrain edits can enclose a centre between two simulation ticks.
    pub fn recover(&self, e: &mut Entity) -> bool {
        let [x, y] = e.centre_px;
        if (self.surface)(x.floor() as i32, y.floor() as i32).is_none_or(|s| s.support_only) {
            return true;
        }
        const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;
        let directions = [[0.0, 1.0], [-DIAGONAL, DIAGONAL], [DIAGONAL, DIAGONAL], [-1.0, 0.0], [1.0, 0.0]];
        for radii in [0.5, 1.0, 1.5, 2.0, 2.5, 3.0] {
            for [dx, dy] in directions {
                let at = [x + self.radius * radii * dx, y + self.radius * radii * dy];
                if (self.surface)(at[0].floor() as i32, at[1].floor() as i32).is_none() && self.contact(at).is_none() {
                    e.centre_px = at;
                    e.velocity_m_s = [0.0; 2];
                    return true;
                }
            }
        }
        false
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
                let Some(surface) = (self.surface)(x, y).filter(|s| !s.support_only || dy > 0.0) else { continue };
                let candidate = if distance_sq > 0.0 {
                    let distance = dmath::sqrt(distance_sq);
                    Contact { normal: [dx / distance, dy / distance], depth_px: r - distance, surface }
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
                    Contact { normal, depth_px: r + d, surface }
                };
                if deepest.as_ref().is_none_or(|c: &Contact| candidate.depth_px > c.depth_px) {
                    deepest = Some(candidate);
                }
            }
        }
        deepest
    }

    pub fn separate(&self, e: &mut Entity, spec: BlobSpec, space: Space) {
        let bounce_min_m_s = space.gravity_m_s2 * space.dt_s;
        for _ in 0..CONTACTS_PER_STEP {
            let Some(contact) = self.contact(e.centre_px) else { break };
            e.resolve(contact, spec, space, bounce_min_m_s);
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
        let restitution = if -into > bounce_min_m_s { dmath::sqrt(spec.restitution * contact.surface.bounce) } else { 0.0 };
        let normal_dv = -(1.0 + restitution) * into;
        let t = [ny, -nx];
        let r = spec.radius_m(space);
        let slip = vx * t[0] + vy * t[1] + self.spin_rad_s * r;
        let friction = dmath::sqrt(spec.friction * contact.surface.grip) * normal_dv;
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
