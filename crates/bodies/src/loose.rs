//! Grip on loose ground (pixel-game-4#223 for the tank's tracks, #285 for a machine's wheels; ADR 0114).
//!
//! On anchored ground a running surface grips through rapier's contacts. On loose ground (sand, soil, snow not packed)
//! the part is held up by the matter's push alone (ADR 0041/0042), which has no shear, so the grip is computed here,
//! one law for every running surface. A footing is a part the matter pushes up on, with no rapier contact: a track
//! station's shoe, or a wheel's tyre. Its surface moves forward over the ground faster than the part by `ahead_m_s`:
//! a track's belt at the drive's speed, which the conveyor sets; a wheel's rim at its axle motor's target turn, which
//! the motor holds while the grip stays within its torque cap. The grip is the force that would take that slip out of the slice this tick (deadbeat), shared among the
//! footings by load, each within Coulomb's limit on its load and what the drive lets it pass on. It goes on the part,
//! and its reaction on the grains under it as a change of their velocity that carries the same momentum.
//!
//! A track's belt is driven by the conveyor, so its grip is a force on the station only, capped by the drive law. A
//! wheel's grip acts at its rim: the same force at the axle, and its torque about the axle, against the motor, which
//! holds the turn only within its torque cap; so the cap there is the motor's, over the rim's lever.

use crate::vehicle::{PITCH, Reaction, drive_law, footprint};
use crate::{Bodies, Pose};
use jp_base::dmath::{DEG, tan};
use rapier2d::prelude::*;
use std::collections::HashMap;

/// Grain layer under a running surface that takes the reaction, pixels deep. ESTIMATE: the shear band under a track or
/// a tyre is a few grain-scale cells; two pixels.
pub const LAYER_PX: f32 = 2.0;

/// Loose ground's Coulomb friction. ESTIMATE: sand's, tan 33 degrees, for sand, soil and snow alike: the GPU's push
/// carries no material. // POTENTIAL: the patch's own material's friction angle, read from the world under it; that
/// moves the tank too, so its hash in loose_tests.rs is re-pinned in the same commit.
pub(crate) fn loose_mu() -> f32 {
    tan(33.0 * DEG)
}

/// One part's footing on loose ground this tick.
struct Footing {
    part: u32,
    /// The matter's push along the hull's up, N.
    n: f32,
    /// How much faster the part's running surface moves forward than the part, over the ground, m/s.
    ahead_m_s: f32,
    /// The most the drive lets it pass on, a friction coefficient over `n`.
    cap: f32,
    /// The grains under it, world m: x0, y0, x1, y1.
    patch: [f32; 4],
    /// Torque about the part's centre per newton of forward grip, m: 0 on a track, the rim's lever on a wheel.
    lever_m: f32,
    /// What the matter's own push already passes on along the hull's forward, N: 0 on a track; on a wheel the GPU
    /// pushes its turning pixels like a paddle, and that comes out of the same Coulomb budget.
    paddle_n: f32,
}

/// The grip on each footing, N forward: the force that brings a slice of `mass` (kg) to its surfaces' speed this tick,
/// over the loose share of the load (rapier's `rock_n` takes the rest), each within its cap on its load, and with
/// what the matter's push already passes on that way (`paddle_n`) within `mu` on it: one Coulomb budget for both.
fn grip(mass: f32, dt: f32, rock_n: f32, mu: f32, feet: &[Footing]) -> Vec<f32> {
    let total: f32 = feet.iter().map(|f| f.n).sum();
    feet.iter()
        .map(|f| {
            let need = mass * f.ahead_m_s / dt * total / (total + rock_n);
            let g = mu.min(f.cap);
            // With no paddle these are g n either way, as before the budget was shared (the tank's pins hold).
            let ahead = (g * f.n).min(mu * f.n - f.paddle_n.max(0.0)).max(0.0);
            let back = (g * f.n).min(mu * f.n + f.paddle_n.min(0.0)).max(0.0);
            (need * f.n / total).clamp(-back, ahead)
        })
        .collect()
}

impl Bodies {
    /// The matter's push on each part this tick, N, as the GPU measured it (body id, force): the grip on loose ground
    /// follows from it. Returns the reactions for the grains under the running surfaces.
    pub fn loose_ground(&mut self, pushes: &[(u32, [f32; 2])], dt: f32, s: f32, grain_kg_m3: f32) -> Vec<Reaction> {
        let mut out = Vec::new();
        let poses: HashMap<u32, Pose> = self.iter().map(|(b, p)| (b.id, p)).collect();
        let mu = loose_mu();
        for vi in 0..self.vehicles.len() {
            let v = &self.vehicles[vi];
            let Some(hull) = poses.get(&v.hull).copied() else { continue };
            let fwd = [v.facing * hull.cos, v.facing * hull.sin];
            let up = [-hull.sin, hull.cos];
            let load = |id: u32| {
                let f = pushes.iter().find(|p| p.0 == id)?.1;
                let n = f[0] * up[0] + f[1] * up[1];
                (n > 0.0 && (id == v.hull || !self.touches_ground(id))).then_some(n)
            };
            let wheels = self.machines.iter().find(|m| m.vehicle == v.id).map(|m| &m.wheels);
            let (feet, mass, rock) = match wheels {
                None => {
                    // The hull on its footprint (#258), and any station whose wheel the grains reach and rapier does not.
                    let parts = std::iter::once(&v.hull).chain(&v.stations);
                    let loads: Vec<(u32, f32)> = parts.filter_map(|&st| load(st).map(|n| (st, n))).collect();
                    self.vehicles[vi].loose_n = loads.clone();
                    self.vehicles[vi].loose_t_n = 0.0;
                    let v = &self.vehicles[vi];
                    let total: f32 = loads.iter().map(|l| l.1).sum();
                    if total <= 0.0 {
                        continue;
                    }
                    let (target, cap) = drive_law(v, hull.vx_m_s.hypot(hull.vy_m_s), total + v.rock_n);
                    let Some(spec) = v.spec else { continue };
                    let vf = hull.vx_m_s * fwd[0] + hull.vy_m_s * fwd[1];
                    let feet = loads
                        .into_iter()
                        .map(|(st, n)| {
                            // Under the footprint, or under the wheel: a station's frame origin is its mask's bottom-left corner.
                            let p = poses.get(&st).copied().unwrap_or(hull);
                            let pitch = PITCH * spec.k;
                            let patch = if st == v.hull {
                                footprint(spec.k).under(&p, v.facing, s, LAYER_PX * s)
                            } else {
                                [
                                    p.x_m.min(p.x_m + pitch * p.cos),
                                    p.y_m - LAYER_PX * s,
                                    p.x_m.max(p.x_m + pitch * p.cos),
                                    p.y_m + pitch * p.sin.max(0.0) + s * 0.5,
                                ]
                            };
                            Footing { part: st, n, ahead_m_s: target - vf, cap, patch, lever_m: 0.0, paddle_n: 0.0 }
                        })
                        .collect();
                    (feet, (spec.mass_kg * v.share) as f32, v.rock_n)
                }
                Some(wheels) => {
                    let mut feet = Vec::new();
                    let mut rock = 0.0;
                    for w in wheels {
                        let Some(n) = load(w.part) else {
                            rock += self.wheel_load(w.part);
                            continue;
                        };
                        let Some(rb) = self.bodies.iter().find(|b| b.id == w.part).and_then(|b| self.world.bodies.get(b.handle)) else { continue };
                        let (c, vel) = (rb.center_of_mass(), rb.linvel());
                        // The motor turns the wheel on the chassis at its target within its torque cap, and the grip
                        // stays within that cap, so the rim runs at the target: its forward speed over the axle, the
                        // chassis's own turn included (rolling forward turns a wheel clockwise facing +x).
                        let Some(motor) = self.world.impulse_joints.get(w.joint).and_then(|j| j.data.motor(JointAxis::AngX)) else { continue };
                        let rim = -v.facing * (motor.target_vel + hull.spin_rad_s) * w.r_m;
                        let vc = vel.x * fwd[0] + vel.y * fwd[1];
                        let torque = motor.max_force;
                        // The tyre's patch on a sinkage of the layer: half a chord sqrt(2 r z) each side of the bottom.
                        let z = LAYER_PX * s;
                        let a = (2.0 * w.r_m * z).sqrt();
                        let bottom = c.y - w.r_m;
                        feet.push(Footing {
                            part: w.part,
                            n,
                            ahead_m_s: rim - vc,
                            cap: torque / (w.r_m * n),
                            patch: [c.x - a, bottom - z, c.x + a, bottom + s * 0.5],
                            // The grip at the rim, -r up from the axle, crossed with forward: r times the facing.
                            lever_m: w.r_m * v.facing,
                            paddle_n: pushes.iter().find(|p| p.0 == w.part).map_or(0.0, |p| p.1[0] * fwd[0] + p.1[1] * fwd[1]),
                        });
                    }
                    // The slice's mass as it now is: the chassis and every part still on it.
                    let parts = std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun);
                    let mass: f64 = parts.filter_map(|id| self.bodies.iter().find(|b| b.id == id)).map(|b| b.mass.mass_kg).sum();
                    let v = &mut self.vehicles[vi];
                    v.loose_n = feet.iter().map(|f| (f.part, f.n)).collect();
                    v.loose_t_n = 0.0;
                    v.rock_n = rock;
                    if feet.is_empty() {
                        continue;
                    }
                    (feet, mass as f32, rock)
                }
            };
            let t = grip(mass, dt, rock, mu, &feet);
            let v = &mut self.vehicles[vi];
            for (f, t) in feet.iter().zip(t) {
                v.loose_t_n += t;
                let force = [fwd[0] * t, fwd[1] * t];
                let [x0, y0, x1, y1] = f.patch;
                let layer_kg = grain_kg_m3 * (x1 - x0) * (y1 - y0) * s;
                out.push(Reaction { rect_m: f.patch, dv_m_s: [-force[0] * dt / layer_kg, -force[1] * dt / layer_kg] });
                self.pending.push((f.part, force, t * f.lever_m));
            }
        }
        out
    }

    /// Whether a part has a rapier contact with anything outside its vehicle.
    pub(crate) fn touches_ground(&self, part: u32) -> bool {
        let Some(b) = self.bodies.iter().find(|b| b.id == part) else { return false };
        let Some(rb) = self.world.bodies.get(b.handle) else { return false };
        rb.colliders().iter().any(|c| self.world.narrow_phase.contact_pairs_with(*c).any(|p| p.has_any_active_contact()))
    }
}
