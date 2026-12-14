//! Forgiveness belongs to the player. External impulses and swimming keep their own gravity.
use super::{Cell, Runner};
use std::sync::OnceLock;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tuning {
    pub ground_g: f32,
    pub bed_g: f32,
    pub steer_g: f32,
    pub coast_g: f32,
    pub water_g: f32,
    pub grace_ticks: u8,
    pub buffer_ticks: u8,
    pub height_px: f32,
    pub release_gravity: f32,
    pub apex_mps: f32,
    pub apex_gravity: f32,
    pub corner_px: i32,
    pub contact_grace_s: f32,
    pub spray_threshold_mps: f32,
    pub spray_hp_per_mps: f32,
    pub spray_max_hp: f32,
}

pub(super) fn tuning() -> &'static Tuning {
    static DATA: OnceLock<Tuning> = OnceLock::new();
    DATA.get_or_init(|| toml::from_str(include_str!("../../../../data/controls.toml")).unwrap_or_else(|e| panic!("controls.toml {e}")))
}

#[derive(Default)]
pub(super) struct Jump {
    grace: u8,
    queue: u8,
    active: bool,
    released: bool,
    room: i32,
}

impl Jump {
    pub(super) fn begin(&mut self, supported: bool, vy: f32, press: bool, held: bool) -> f32 {
        let t = tuning();
        if supported && vy <= 0. {
            // A trailing foot may probe support again during a fall. Only a planted
            // foot or an actual landing earns a fresh window.
            if vy == 0. || self.grace == 0 {
                // finish() also runs on the last supported tick and on edge tick zero.
                self.grace = t.grace_ticks + 2;
            }
            self.active = false;
        }
        if press {
            self.queue = t.buffer_ticks + 1;
        }
        if !self.active {
            return 1.;
        }
        self.released |= !held;
        if vy < -t.apex_mps {
            self.active = false;
        } else if self.released && vy > 0. {
            return t.release_gravity;
        } else if !self.released && vy <= t.apex_mps {
            return t.apex_gravity;
        }
        1.
    }

    pub(super) fn launch(&mut self, supported: bool, d: i32) -> bool {
        if self.queue == 0 || (!supported && self.grace == 0) {
            return false;
        }
        *self = Self { active: true, room: tuning().corner_px * d, ..Self::default() };
        true
    }

    pub(super) fn finish(&mut self) {
        self.grace = self.grace.saturating_sub(1);
        self.queue = self.queue.saturating_sub(1);
    }

    pub(super) fn bonk(&mut self) {
        self.active = false;
    }
}

impl Runner {
    pub(super) fn clear_lip(&mut self, next: [f32; 2], get: &impl Fn(i32, i32) -> Cell) -> bool {
        if !self.jump.active {
            return false;
        }
        let mut blocked = [false; 2];
        for step in 1..=self.jump.room {
            for (side, sign) in [-1., 1.].into_iter().enumerate() {
                let x = next[0] + sign * step as f32;
                blocked[side] |= self.shape().hit([x, self.at[1]], get).is_some();
                if !blocked[side] && self.shape().hit([x, next[1]], get).is_none() {
                    self.at = [x, next[1]];
                    self.jump.room -= step;
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(held: usize, again: bool, roof: bool) -> (f32, f32) {
        let mut r = Runner::new([0., 0.], 1);
        let mut high = 0_f32;
        let mut last = 0.;
        for t in 0..75 {
            r.input.jump = t == 4 || (again && t == 18);
            r.input.swim_held = (4..4 + held).contains(&t);
            r.step(1. / 60., 0.015, 9.81, [0.; 2], |_, y| Cell { hard: y < 0 || (roof && y >= 48), ..Cell::default() }, |_, _, _| {});
            high = high.max(r.at[1]);
            if r.at[1] > 2. {
                last = t as f32;
            }
        }
        assert!(r.grounded && r.at[1].abs() < 1.);
        (high, last)
    }

    #[test]
    fn dry_release_shortens_a_jump_and_a_second_press_cannot_restart_it() {
        let tap = arc(1, false, false);
        let held = arc(50, false, false);
        assert!(tap.0 > 18. && tap.0 + 8. < held.0 && tap.1 < held.1, "{tap:?} {held:?}");
        assert_eq!(held, arc(50, true, false));
        assert!(arc(50, false, true).0 < 21.);
    }

    #[test]
    fn falling_from_spawn_has_no_grace_or_permanent_buffer() {
        let mut r = Runner::new([0., 130.], 1);
        r.input.jump = true;
        r.input.swim_held = true;
        for _ in 0..65 {
            r.step(1. / 60., 0.015, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
            assert!(r.v[1] <= 0.);
        }
        assert!(r.grounded);
    }
}
