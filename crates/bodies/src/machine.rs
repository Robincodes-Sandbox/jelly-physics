//! Machines (pixel-game-4#272, ADR 0109): the parts every driven or laid host is built from, and a machine described
//! by data from them.
//!
//! The parts: a part is a pixel body (vehicle.rs `add_part`, its mass the slice's share of the machine's); a weld holds
//! two parts as one and can break; an axle lets two parts turn about a point, within limits, with an optional motor
//! that holds an angle (a servo of a frequency and damping ratio on the load's inertia) or turns at a speed under a
//! torque the drive sets each tick; a slider springs one part along an axis of another (the tank's road-wheel stations).
//! The tank (vehicle.rs) and the placed turret (turret.rs) put their guns on `axle` with a `Servo` and the tank's
//! stations on `slider`; their drawings and figures stay in code with their sources. A machine of `MachineSpec` is all
//! data: data/machines.toml, read by jp-play, built here (machine_build.rs) and driven (machine_drive.rs).
//!
//! Units: metres, kilograms, seconds, newtons, watts; angles in radians here, degrees in the data. Every figure is the
//! whole machine's; the slice takes `share = s / depth_m` of mass, power, force and torque, as the tank does.

use rapier2d::prelude::*;

/// A second-order loop about a joint: its natural frequency, Hz, and damping ratio, on a load of `inertia` (kg m2 on an
/// axle, kg on a slider). Stiffness I w^2 and damping 2 zeta I w, w = 2 pi hz: the load rings at hz, settling by zeta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Servo {
    pub hz: f64,
    pub damping_ratio: f64,
}

impl Servo {
    /// (stiffness, damping) for a load of `inertia`.
    pub fn gains(&self, inertia: f64) -> (f64, f64) {
        let w = 2.0 * std::f64::consts::PI * self.hz;
        (inertia * w * w, 2.0 * self.damping_ratio * inertia * w)
    }
}

/// A joint's motor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Motor {
    /// Holds `target` (rad, or m on a slider) as a spring of `stiffness` and `damping` (force-based: the gains are the
    /// load's own, Servo::gains), at most `max` N m (or N); None, uncapped.
    Position { target: f32, stiffness: f32, damping: f32, max: Option<f32> },
    /// Turns at a speed set each tick, under a torque cap set each tick (machine_drive.rs): built braked, at rest.
    Velocity,
}

/// Mirrored limits: `lo..hi` as drawn facing +x, taken by `facing` and put in order.
pub(crate) fn limits(lo: f32, hi: f32, facing: f32) -> [f32; 2] {
    [(lo * facing).min(hi * facing), (lo * facing).max(hi * facing)]
}

/// An axle: body 2 turns about `anchor2` (its frame) held at `anchor1` (body 1's frame), within `lim` (rad), the two
/// parts never touching each other.
pub(crate) fn axle(anchor1: [f32; 2], anchor2: [f32; 2], lim: Option<[f32; 2]>, motor: Option<Motor>) -> RevoluteJointBuilder {
    let mut j = RevoluteJointBuilder::new().local_anchor1(Vector::new(anchor1[0], anchor1[1])).local_anchor2(Vector::new(anchor2[0], anchor2[1]));
    if let Some(l) = lim {
        j = j.limits(l);
    }
    match motor {
        Some(Motor::Position { target, stiffness, damping, max }) => {
            j = j.motor_model(MotorModel::ForceBased).motor_position(target, stiffness, damping);
            if let Some(m) = max {
                j = j.motor_max_force(m);
            }
        }
        Some(Motor::Velocity) => j = j.motor_model(MotorModel::AccelerationBased).motor_velocity(0.0, 0.0).motor_max_force(0.0),
        None => {}
    }
    j.contacts_enabled(false)
}

/// A slider: body 2 moves along `axis` of body 1 (unit, body 1's frame), held parallel, within `lim` (m).
pub(crate) fn slider(axis: [f32; 2], anchor1: [f32; 2], anchor2: [f32; 2], lim: [f32; 2], motor: Motor) -> PrismaticJointBuilder {
    let mut j = PrismaticJointBuilder::new(Vector::new(axis[0], axis[1]))
        .local_anchor1(Vector::new(anchor1[0], anchor1[1]))
        .local_anchor2(Vector::new(anchor2[0], anchor2[1]))
        .limits(lim);
    if let Motor::Position { target, stiffness, damping, max } = motor {
        j = j.motor_model(MotorModel::ForceBased).motor_position(target, stiffness, damping);
        if let Some(m) = max {
            j = j.motor_max_force(m);
        }
    }
    j.contacts_enabled(false)
}

/// A weld: the two parts held as one at `anchor1` / `anchor2` (each in its own body's frame), not touching each other.
pub(crate) fn weld(anchor1: [f32; 2], anchor2: [f32; 2]) -> FixedJointBuilder {
    FixedJointBuilder::new().local_anchor1(Vector::new(anchor1[0], anchor1[1])).local_anchor2(Vector::new(anchor2[0], anchor2[1])).contacts_enabled(false)
}

/// The gun layer's loop on the tank and the placed turret: stiff enough to hold the gun's weight about the trunnion
/// within a fraction of a degree. ESTIMATE, a 4 Hz loop well damped.
pub(crate) const LAYER: Servo = Servo { hz: 4.0, damping_ratio: 0.9 };

/// A machine described by data: its parts, the joints between them, and its drive, every figure the whole machine's.
/// The drawing is laid out facing +x in the machine's frame: x forward from its rear, y up from the ground under it at
/// rest, metres.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineSpec {
    pub kind: &'static str,
    /// The machine's depth across the slice, m (its tyres' width on the ground, both sides): the slice carries
    /// s / depth_m of it.
    pub depth_m: f64,
    /// The first part is the chassis: the vehicle's hull, what the drive and the selector follow.
    pub parts: Vec<PartSpec>,
    pub joints: Vec<JointSpec>,
    pub drive: DriveSpec,
    /// The drawing's length scale (ADR 0107): 1 for the real machine, b for the toy one `at_scale(b)` makes.
    pub k: f32,
}

/// One part: a pixel body of `mass_kg` spread evenly over its drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct PartSpec {
    pub name: String,
    pub mass_kg: f64,
    /// Its colliders' Coulomb friction coefficient against anything, the least of the two taken.
    pub friction: f32,
    pub shapes: Vec<Shape>,
}

/// A piece of a part's drawing, in the machine's frame, of a material of the table. `solid`, it is also a collider;
/// otherwise drawn and weighed only.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub form: Form,
    pub material: String,
    pub solid: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// x0, y0, x1, y1.
    Rect([f32; 4]),
    /// Centre x, y and radius.
    Disc([f32; 3]),
    /// A convex polygon's corners, counter-clockwise.
    Poly(Vec<[f32; 2]>),
}

/// A joint between part `a` (the one it hangs from) and part `b`, at `at` in the machine's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct JointSpec {
    pub a: String,
    pub b: String,
    pub at: [f32; 2],
    pub kind: JointKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointKind {
    /// Held as one until it carries more than `strength_n` (the whole machine's, N) or the pixels under it are struck.
    Weld { strength_n: f64 },
    /// `b` is a driven wheel on an axle at its centre.
    Wheel,
    /// `b` is laid on an axle by a position servo, as a gun is (the vehicle's lay): the one arm a machine has.
    Arm(ArmSpec),
    /// `b` is tilted on an axle of `a` by a position servo of its own (a bucket's crowd and dump, machine_tilt.rs), on
    /// pins that shear as a weld does past `strength_n` (the whole machine's, N). `reach_m` is unused.
    Tilt { arm: ArmSpec, strength_n: f64 },
}

/// A laid arm: its limits from the drawn pose, rad (the drawing is its zero), how fast its layer moves it, rad/s, its
/// servo on the inertia it carries about the axle, the most torque it has, N m (the whole machine's), and its reach
/// from the axle along the part's x, m (the vehicle's `barrel_m`: where the selector's sight starts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmSpec {
    pub min_rad: f32,
    pub max_rad: f32,
    pub rate_rad_s: f32,
    pub servo: Servo,
    pub max_torque_nm: f64,
    pub reach_m: f32,
}

/// The drive, as the tank's (vehicle.rs `drive_law`) on wheels: the engine's power through the driveline toward the
/// throttle's speed, at most the lowest gear's pull, less the tyres' rolling resistance; off the throttle the brakes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveSpec {
    pub power_w: f64,
    pub driveline_eff: f64,
    pub governed_m_s: f64,
    pub reverse_m_s: f64,
    /// The most the wheels can pull in the lowest gear, a fraction of the weight.
    pub max_tractive: f64,
    /// The tyres' rolling resistance on hard ground, a fraction of the weight.
    pub rolling: f64,
    /// The most the brakes hold, a fraction of the weight.
    pub brake: f64,
}

impl MachineSpec {
    /// The machine taken by length factor `b` by the scale laws of the tank's `at_scale` (ADR 0107): lengths b, masses
    /// b^3, speeds sqrt(b), rates and frequencies 1/sqrt(b), power b^3.5, forces b^3, torques b^4. At b = 1, unchanged.
    pub fn at_scale(&self, b: f32) -> MachineSpec {
        let (l, m, v) = (f64::from(b), f64::from(b).powi(3), f64::from(b).sqrt());
        let len = |p: [f32; 2]| [p[0] * b, p[1] * b];
        let arm_at = |a: ArmSpec| ArmSpec {
            rate_rad_s: a.rate_rad_s / v as f32,
            servo: Servo { hz: a.servo.hz / v, ..a.servo },
            max_torque_nm: a.max_torque_nm * m * l,
            reach_m: a.reach_m * b,
            ..a
        };
        let parts = self
            .parts
            .iter()
            .map(|p| PartSpec {
                mass_kg: p.mass_kg * m,
                shapes: p
                    .shapes
                    .iter()
                    .map(|s| Shape {
                        form: match &s.form {
                            Form::Rect(r) => Form::Rect(r.map(|q| q * b)),
                            Form::Disc(d) => Form::Disc(d.map(|q| q * b)),
                            Form::Poly(c) => Form::Poly(c.iter().map(|q| len(*q)).collect()),
                        },
                        ..s.clone()
                    })
                    .collect(),
                ..p.clone()
            })
            .collect();
        let joints = self
            .joints
            .iter()
            .map(|j| JointSpec {
                at: len(j.at),
                kind: match j.kind {
                    JointKind::Weld { strength_n } => JointKind::Weld { strength_n: strength_n * m },
                    JointKind::Wheel => JointKind::Wheel,
                    JointKind::Arm(a) => JointKind::Arm(arm_at(a)),
                    JointKind::Tilt { arm, strength_n } => JointKind::Tilt { arm: arm_at(arm), strength_n: strength_n * m },
                },
                ..j.clone()
            })
            .collect();
        let d = self.drive;
        let drive = DriveSpec { power_w: d.power_w * m * v, governed_m_s: d.governed_m_s * v, reverse_m_s: d.reverse_m_s * v, ..d };
        MachineSpec { depth_m: self.depth_m * l, parts, joints, drive, k: self.k * b, ..self.clone() }
    }

    /// The whole machine's mass, kg.
    pub fn mass_kg(&self) -> f64 {
        self.parts.iter().map(|p| p.mass_kg).sum()
    }
}
