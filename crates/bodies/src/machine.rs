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
    let mut j = RevoluteJointBuilder::new()
        .local_anchor1(Vector::new(anchor1[0], anchor1[1]))
        .local_anchor2(Vector::new(anchor2[0], anchor2[1]));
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
    FixedJointBuilder::new()
        .local_anchor1(Vector::new(anchor1[0], anchor1[1]))
        .local_anchor2(Vector::new(anchor2[0], anchor2[1]))
        .contacts_enabled(false)
}

/// The gun layer's loop on the tank and the placed turret: stiff enough to hold the gun's weight about the trunnion
/// within a fraction of a degree. ESTIMATE, a 4 Hz loop well damped.
pub(crate) const LAYER: Servo = Servo { hz: 4.0, damping_ratio: 0.9 };
