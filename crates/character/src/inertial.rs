//! Inertialization (Bollo, "Inertialization: High-Performance Animation Transitions in Gears of War", GDC 2018;
//! ADR 0065 layer 2): at a switch of target pose, the old pose's offset from the new one and the offset's velocity
//! decay to zero over t1 by a quintic with zero velocity and acceleration at t1. Added to the new target, the pose is
//! continuous in value and velocity at the switch and exactly the new target from t1 on. No cross-fade, and nothing
//! is evaluated of the old target after the switch.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inertial {
    x0: f32,
    v0: f32,
    a0: f32,
    a: f32,
    b: f32,
    c: f32,
    t1: f32,
}

impl Inertial {
    /// The decay of offset `x0` moving at `v0` over `t1` seconds. A t1 that is not above zero, or any non-finite
    /// input, decays at once: the offset is zero throughout.
    pub fn new(x0: f32, v0: f32, t1: f32) -> Inertial {
        if !(x0.is_finite() && v0.is_finite() && t1.is_finite() && t1 > 0.0) {
            return Inertial { x0: 0.0, v0: 0.0, a0: 0.0, a: 0.0, b: 0.0, c: 0.0, t1: 0.0 };
        }
        let (t2, t3) = (t1 * t1, t1 * t1 * t1);
        let a0 = (-8.0 * v0 * t1 - 20.0 * x0) / t2;
        let a = -(a0 * t2 + 6.0 * v0 * t1 + 12.0 * x0) / (2.0 * t3 * t2);
        let b = (3.0 * a0 * t2 + 16.0 * v0 * t1 + 30.0 * x0) / (2.0 * t2 * t2);
        let c = -(3.0 * a0 * t2 + 12.0 * v0 * t1 + 20.0 * x0) / (2.0 * t3);
        Inertial { x0, v0, a0, a, b, c, t1 }
    }

    /// From the old and new targets' values and velocities at the switch.
    pub fn switch(old: f32, old_v: f32, new: f32, new_v: f32, t1: f32) -> Inertial {
        Inertial::new(old - new, old_v - new_v, t1)
    }

    /// For angles: the offset taken the short way round.
    pub fn switch_angle(old: f32, old_v: f32, new: f32, new_v: f32, t1: f32) -> Inertial {
        Inertial::new(crate::ik::wrap_pi(old - new), old_v - new_v, t1)
    }

    /// The offset `t` seconds after the switch: x0 at 0, exactly 0 from t1 on.
    pub fn offset(&self, t: f32) -> f32 {
        if t.is_nan() || t >= self.t1 {
            return 0.0;
        }
        let t = t.max(0.0);
        ((((self.a * t + self.b) * t + self.c) * t + 0.5 * self.a0) * t + self.v0) * t + self.x0
    }

    /// The offset's velocity: v0 at 0, exactly 0 from t1 on.
    pub fn velocity(&self, t: f32) -> f32 {
        if t.is_nan() || t >= self.t1 {
            return 0.0;
        }
        let t = t.max(0.0);
        (((5.0 * self.a * t + 4.0 * self.b) * t + 3.0 * self.c) * t + self.a0) * t + self.v0
    }
}
