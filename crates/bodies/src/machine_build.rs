//! A machine of `MachineSpec` built from the parts (machine.rs, ADR 0109): each part a pixel body of the slice's share
//! of its mass, each joint a weld, a driven wheel's axle or the laid arm's, and the whole a vehicle record (vehicle.rs)
//! so the selector, the lay, damage, debris and removal treat it as they treat the tank.

use crate::machine::{Form, JointKind, MachineSpec, Motor, axle, limits, weld};
use crate::machine_drive::{Machine, Weld, Wheel};
use crate::machine_tilt::Tilt;
use crate::vehicle::{Drawing, Lay, Vehicle, groups, in_disc, in_poly};
use crate::{Bodies, MassProps};
use jp_materials::{Settings, Table};
use rapier2d::prelude::*;

/// A part as built: its body, the drawing's corner in the machine frame (its body frame's origin), its mass.
struct Built {
    id: u32,
    handle: RigidBodyHandle,
    corner: [f32; 2],
    mass: MassProps,
}

impl Bodies {
    /// Adds a machine of `spec` with the middle of its wheels on the ground at (x_m, ground_y_m), facing +x or -x.
    /// Returns the vehicle's id; an error names what in the spec is missing (a material, a part, a wheel's disc).
    pub fn add_machine(&mut self, table: &Table, settings: &Settings, spec: &MachineSpec, x_m: f32, ground_y_m: f32, facing: f32) -> Result<u32, String> {
        let s = settings.pixel_size_m;
        let share = f64::from(s) / spec.depth_m;
        let f = if facing < 0.0 { -1.0f32 } else { 1.0 };
        let vid = self.vehicles.iter().map(|v| v.id + 1).max().unwrap_or(0);
        let g = groups(vid);
        let wheels_x: Vec<f32> = spec.joints.iter().filter(|j| j.kind == JointKind::Wheel).map(|j| j.at[0]).collect();
        let mid = if wheels_x.is_empty() { 0.0 } else { wheels_x.iter().sum::<f32>() / wheels_x.len() as f32 };
        // The machine frame's origin in the world, lifted clear as the tank is; mirrored drawings flip about x = 0.
        let origin = [x_m - f * mid, ground_y_m + 0.02 * spec.k];
        let mx = |p: [f32; 2]| [f * p[0], p[1]];
        let mut built: Vec<Built> = Vec::new();
        for part in &spec.parts {
            let mut forms = Vec::new();
            for sh in &part.shapes {
                let m = table.id(&sh.material).ok_or(format!("machine {}: no material {}", spec.kind, sh.material))?.0;
                let form = match &sh.form {
                    Form::Rect(r) => Form::Rect([(f * r[0]).min(f * r[2]), r[1], (f * r[0]).max(f * r[2]), r[3]]),
                    Form::Disc(d) => Form::Disc([f * d[0], d[1], d[2]]),
                    Form::Poly(c) => Form::Poly(c.iter().map(|q| mx(*q)).collect()),
                };
                forms.push((form, m, sh.solid));
            }
            let bounds = forms.iter().fold([f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY], |b, (form, _, _)| {
                let r = extent(form);
                [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])]
            });
            if !bounds.iter().all(|q| q.is_finite()) || bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
                return Err(format!("machine {}: part {} has no drawing", spec.kind, part.name));
            }
            let at = |x: f32, y: f32| -> u16 { forms.iter().find(|(form, _, _)| inside(form, x, y)).map_or(0, |(_, m, _)| *m) };
            let d = Drawing { x0: bounds[0], y0: bounds[1], x1: bounds[2], y1: bounds[3], at: &at };
            let (c, j) = d.moments();
            let kg = part.mass_kg * share;
            let mass = MassProps { mass_kg: kg, com_m: c, inertia_kg_m2: kg * j };
            if !(kg > 0.0 && mass.inertia_kg_m2 > 0.0 && c.iter().all(|q| q.is_finite())) {
                return Err(format!("machine {}: part {} has no mass", spec.kind, part.name));
            }
            let mut colliders = Vec::new();
            for (form, _, _) in forms.iter().filter(|q| q.2) {
                let cb = match form {
                    Form::Rect(r) => {
                        ColliderBuilder::cuboid((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0).translation(Vector::new((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0))
                    }
                    Form::Disc(q) => ColliderBuilder::ball(q[2]).translation(Vector::new(q[0], q[1])),
                    Form::Poly(c) => {
                        let pts: Vec<Vector> = c.iter().map(|q| Vector::new(q[0], q[1])).collect();
                        ColliderBuilder::convex_hull(&pts).ok_or(format!("machine {}: part {} has a flat polygon", spec.kind, part.name))?
                    }
                };
                colliders.push(cb.friction(part.friction).friction_combine_rule(CoefficientCombineRule::Min).restitution(0.0).collision_groups(g));
            }
            let (id, handle) = self.add_part(&d, s, mass, colliders, origin);
            built.push(Built { id, handle, corner: [bounds[0], bounds[1]], mass });
        }
        let index = |name: &str| spec.parts.iter().position(|p| p.name == name).ok_or(format!("machine {}: no part {}", spec.kind, name));
        // A machine-frame point in part i's body frame.
        let local = |i: usize, p: [f32; 2]| [f * p[0] - built[i].corner[0], p[1] - built[i].corner[1]];
        let (mut wheels, mut welds, mut arm, mut tilt) = (Vec::new(), Vec::new(), None, None);
        // A servo's load: part `b` and what is welded or tilted on it, about the machine-frame point `at`.
        let carried = |b: usize, at: [f32; 2]| -> Result<f64, String> {
            let pivot = [f64::from(mx(at)[0]), f64::from(at[1])];
            let name = &spec.parts[b].name;
            let mut on = vec![b];
            for w in spec.joints.iter().filter(|w| matches!(w.kind, JointKind::Weld { .. } | JointKind::Tilt { .. }) && &w.a == name) {
                on.push(index(&w.b)?);
            }
            Ok(on
                .into_iter()
                .map(|i| {
                    let m = built[i].mass;
                    let (dx, dy) = (m.com_m[0] - pivot[0], m.com_m[1] - pivot[1]);
                    m.inertia_kg_m2 + m.mass_kg * (dx * dx + dy * dy)
                })
                .sum())
        };
        for jt in &spec.joints {
            let (a, b) = (index(&jt.a)?, index(&jt.b)?);
            let (la, lb) = (local(a, jt.at), local(b, jt.at));
            let (ha, hb) = (built[a].handle, built[b].handle);
            match jt.kind {
                JointKind::Weld { strength_n } => {
                    let joint = self.world.insert_impulse_joint(ha, hb, weld(la, lb));
                    welds.push(Weld { a: built[a].id, b: built[b].id, joint: Some(joint), anchor_a: la, anchor_b: lb, strength_n: strength_n * share });
                }
                JointKind::Wheel => {
                    let r = wheel_radius(spec, b, jt.at).ok_or(format!("machine {}: wheel {} has no disc at its axle", spec.kind, jt.b))?;
                    let joint = self.world.insert_impulse_joint(ha, hb, axle(la, lb, None, Some(Motor::Velocity)));
                    for c in self.world.bodies.get(hb).map(|rb| rb.colliders().to_vec()).unwrap_or_default() {
                        self.tyres.insert(c, r);
                    }
                    wheels.push(Wheel { part: built[b].id, joint, r_m: r });
                }
                JointKind::Arm(sp) => {
                    // The servo's load: the arm and what is welded or tilted on it, about the axle.
                    let (k, c) = sp.servo.gains(carried(b, jt.at)?);
                    let lay = Motor::Position { target: 0.0, stiffness: k as f32, damping: c as f32, max: Some((sp.max_torque_nm * share) as f32) };
                    let joint = self.world.insert_impulse_joint(ha, hb, axle(la, lb, Some(limits(sp.min_rad, sp.max_rad, f)), Some(lay)));
                    arm = Some((b, joint, sp, lb));
                }
                JointKind::Tilt { arm: sp, strength_n } => {
                    // Its own servo on the tilted part alone; its pins are a weld's record, so they shear as one.
                    let (k, c) = sp.servo.gains(carried(b, jt.at)?);
                    let crowd = Motor::Position { target: 0.0, stiffness: k as f32, damping: c as f32, max: Some((sp.max_torque_nm * share) as f32) };
                    let joint = self.world.insert_impulse_joint(ha, hb, axle(la, lb, Some(limits(sp.min_rad, sp.max_rad, f)), Some(crowd)));
                    let (ia, ib) = (built[a].id, built[b].id);
                    tilt = Some(Tilt { weld: welds.len(), a: ia, b: ib, min_rad: sp.min_rad, max_rad: sp.max_rad, rate_rad_s: sp.rate_rad_s, angle: 0.0 });
                    welds.push(Weld { a: ia, b: ib, joint: Some(joint), anchor_a: la, anchor_b: lb, strength_n: strength_n * share });
                }
            }
        }
        // Predictive contacts a tick ahead at the governed speed, as the tank's.
        let ahead = 1.5 * spec.drive.governed_m_s as f32 / settings.tick_hz as f32;
        for b in &built {
            if let Some(rb) = self.world.bodies.get_mut(b.handle) {
                rb.set_soft_ccd_prediction(ahead);
            }
        }
        let gun = arm.map(|a| built[a.0].id);
        let lay = arm.map_or(
            Lay { elev_min: 0.0, elev_max: 0.0, elev_rate: 0.0, trunnion: [0.0, 0.0], barrel_m: 0.0, target: None, wanted: 0.0 },
            |(_, _, sp, lb)| Lay {
                elev_min: sp.min_rad,
                elev_max: sp.max_rad,
                elev_rate: sp.rate_rad_s,
                trunnion: lb,
                barrel_m: sp.reach_m,
                target: None,
                wanted: 0.0,
            },
        );
        let hull = built.first().ok_or(format!("machine {}: no parts", spec.kind))?.id;
        self.vehicles.push(Vehicle {
            id: vid,
            kind: spec.kind,
            spec: None,
            lay,
            facing: f,
            share,
            weight_n: spec.mass_kg() * share * f64::from(settings.gravity_m_s2),
            hull,
            stations: built.iter().skip(1).map(|b| b.id).filter(|id| Some(*id) != gun).collect(),
            gun,
            throttle: 0.0,
            elevate: 0.0,
            elevation: 0.0,
            gun_joint: arm.map(|a| a.1),
            rock_n: 0.0,
            loose_n: Vec::new(),
            belt_m_s: 0.0,
            cap_n: 0.0,
            loose_t_n: 0.0,
        });
        self.machines.push(Machine::new(vid, spec.drive, spec.k, wheels, welds, tilt));
        Ok(vid)
    }
}

fn extent(form: &Form) -> [f32; 4] {
    match form {
        Form::Rect(r) => *r,
        Form::Disc(d) => [d[0] - d[2], d[1] - d[2], d[0] + d[2], d[1] + d[2]],
        Form::Poly(c) => c.iter().fold([f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY], |b, q| {
            [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
        }),
    }
}

fn inside(form: &Form, x: f32, y: f32) -> bool {
    match form {
        Form::Rect(r) => x >= r[0] && x < r[2] && y >= r[1] && y < r[3],
        Form::Disc(d) => in_disc(*d, x, y),
        Form::Poly(c) => in_poly(c, x, y),
    }
}

/// A wheel's rolling radius: the largest disc of part `b` with its centre at the axle `at` (machine frame).
fn wheel_radius(spec: &MachineSpec, b: usize, at: [f32; 2]) -> Option<f32> {
    let near = |d: &[f32; 3]| (d[0] - at[0]).hypot(d[1] - at[1]) < 1e-3 * spec.k;
    spec.parts.get(b)?.shapes.iter().filter_map(|s| if let Form::Disc(d) = &s.form { near(d).then_some(d[2]) } else { None }).reduce(f32::max)
}
