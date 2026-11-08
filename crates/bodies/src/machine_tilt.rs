//! A machine's tilted part (pixel-game-4#301): a bucket on an axle of its boom, crowded back to carry and dumped by a
//! position servo of its own, on pins that shear as a weld does (its record is among the machine's welds, so its load,
//! breaking and parting are a weld's). And the servos' torque as their law gives it, for the record: what the boom's and
//! the bucket's hydraulics hold, which rises with what the bucket carries (the matter's push on it, ADR 0042).

use crate::Bodies;
use rapier2d::prelude::*;

/// The tilt as built: which weld record holds its pins, the parts it joins, its limits and rate as drawn facing +x,
/// rad and rad/s, and the angle ordered now, rad from the drawn pose.
pub(crate) struct Tilt {
    pub weld: usize,
    pub a: u32,
    pub b: u32,
    pub min_rad: f32,
    pub max_rad: f32,
    pub rate_rad_s: f32,
    pub angle: f32,
}

impl Tilt {
    /// The ordered angle a tick of `dt` on: toward `to` at the rate where one is ordered, else by `rate` (-1 to 1) of
    /// it, within the limits.
    pub(crate) fn slew(&mut self, to: Option<f32>, rate: f32, dt: f32) {
        let step = self.rate_rad_s * dt;
        let next = match to {
            Some(want) => self.angle + (want.clamp(self.min_rad, self.max_rad) - self.angle).clamp(-step, step),
            None => self.angle + rate.clamp(-1.0, 1.0) * step,
        };
        self.angle = next.clamp(self.min_rad, self.max_rad);
    }
}

impl Bodies {
    /// Before a rigid step: machine `mi`'s tilt slewed toward its intent and its servo's target set; nothing once its
    /// pins have sheared.
    pub(crate) fn drive_tilt(&mut self, mi: usize, dt: f32) {
        let Some(m) = self.machines.get_mut(mi) else { return };
        let (to, rate) = (m.intent.tilt_to, m.intent.tilt);
        let Some(t) = m.tilt.as_mut() else { return };
        t.slew(to, rate, dt);
        let (angle, joint, vid) = (t.angle, m.welds.get(t.weld).and_then(|w| w.joint), m.vehicle);
        let facing = self.vehicles.iter().find(|v| v.id == vid).map_or(1.0, |v| v.facing);
        if let Some(j) = joint.and_then(|h| self.world.impulse_joints.get_mut(h, true))
            && let Some(mo) = j.data.motor(JointAxis::AngX)
        {
            let (stiff, damp) = (mo.stiffness, mo.damping);
            j.data.set_motor_position(JointAxis::AngX, angle * facing, stiff, damp);
        }
    }

    /// Part `b`'s angle on part `a` now, rad anticlockwise, and its turn on it, rad/s.
    pub(crate) fn relative_turn(&self, a: u32, b: u32) -> Option<(f32, f32)> {
        let (pa, pb) = (self.get(a)?.1, self.get(b)?.1);
        let angle = (pb.sin * pa.cos - pb.cos * pa.sin).atan2(pb.cos * pa.cos + pb.sin * pa.sin);
        Some((angle, pb.spin_rad_s - pa.spin_rad_s))
    }

    /// The torque the position servo on `joint` (part `b` on part `a`) gives now by its law, N m, the slice's,
    /// anticlockwise: its stiffness times the angle short of its target, less its damping times the turn, within its
    /// cap. Held still, it is what the load on the joint asks of it.
    pub(crate) fn servo_torque(&self, joint: ImpulseJointHandle, a: u32, b: u32) -> f32 {
        let Some(mo) = self.world.impulse_joints.get(joint).and_then(|j| j.data.motor(JointAxis::AngX)) else { return 0.0 };
        let Some((angle, turn)) = self.relative_turn(a, b) else { return 0.0 };
        let tau = mo.stiffness * (mo.target_pos - angle) - mo.damping * (turn - mo.target_vel);
        if tau.is_finite() { tau.clamp(-mo.max_force, mo.max_force) } else { 0.0 }
    }
}
