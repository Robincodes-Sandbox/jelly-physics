//! Muscle tone (ADR 0065): each state's motor frequency and damping, the root spring's caps and the assist's, and the
//! ramp a state's frequency takes on entering it (get-up rises from 6 to 25 rad/s over 0.2 s).

use crate::data::Tone;
use crate::skeleton::Skeleton;

/// A tone held since `since_s` seconds ago.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub tone: Tone,
    pub since_s: f32,
}

impl Held {
    pub fn new(tone: Tone) -> Held {
        Held { tone, since_s: 0.0 }
    }

    /// The motors' natural frequency now, rad/s: the state's, or on the way to it from `w_from_rad_s`.
    pub fn w_rad_s(&self) -> f32 {
        let t = &self.tone;
        match (t.w_from_rad_s, t.ramp_s) {
            (Some(from), Some(ramp)) if ramp > 0.0 && self.since_s < ramp => from + (t.w_rad_s - from) * (self.since_s / ramp).max(0.0),
            _ => t.w_rad_s,
        }
    }

    pub fn advance(&mut self, dt_s: f32) {
        self.since_s += dt_s.max(0.0);
    }

    /// Per joint, by segment: the frequency and damping ratio to hand the rig; the root's entries are unused.
    pub fn gains(&self, sk: &Skeleton) -> (Vec<f32>, Vec<f32>) {
        let n = sk.segments.len();
        (vec![self.w_rad_s(); n], vec![self.tone.zeta; n])
    }
}
