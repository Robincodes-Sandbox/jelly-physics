//! Sample a load-bearing patch at the scale of a boot, independently of which foot the sprite has raised.
use super::{Cell, Runner};

const STEP_PX: i32 = 7;
/// Just under one authored pixel per 60 Hz stride tick on loose ground (ADR 0159).
pub(super) const BED_SPEED_PX_S: f32 = 57.;
/// The highest toe probe includes the three packed rows above a climbable step.
pub const FOOT_CONTACT_PX: i32 = STEP_PX + 3;
pub(super) const TOE_PX: i32 = 11;
const NO_BED: i32 = -100;

#[derive(Default)]
pub(super) struct Bed {
    pub height: Option<f32>,
    pub level: bool,
    pub cohesive: bool,
    pub blocked: [bool; 2],
}

impl Runner {
    pub(super) fn bed(&self, get: &impl Fn(i32, i32) -> Cell) -> Bed {
        let [x, y] = self.at.map(|v| v.round() as i32);
        let d = self.d;
        let mut cohesive = false;
        let mut row = |u: i32, h: i32| {
            let mut grain = 0;
            let mut backed = 0;
            for i in -1..=1 {
                let c = get(x + (u + i) * d, y + h * d - 1);
                cohesive |= c.grain && c.cohesion_pa > 0.;
                grain += i32::from(c.grain);
                backed += i32::from(c.grain || c.hard);
            }
            (grain, backed)
        };
        let mut blocked = [false; 2];
        let mut levels = [-TOE_PX, -8, -4, 0, 4, 8, TOE_PX].map(|u| {
            // A tall face cannot be climbed one step each tick. Require a crest
            // within reach, with filled rows supporting it from below.
            let mut samples = [(0, 0); (FOOT_CONTACT_PX + 7) as usize];
            for (i, sample) in samples.iter_mut().enumerate() {
                *sample = row(u, i as i32 - 6);
            }
            if samples[(STEP_PX + 7) as usize..].iter().all(|r| r.0 >= 2) {
                if u.abs() == TOE_PX {
                    blocked[usize::from(u > 0)] = true;
                }
                return NO_BED;
            }
            for h in (-4..=STEP_PX).rev() {
                let i = (h + 6) as usize;
                if samples[i].0 >= 2 && samples[i - 2..i].iter().all(|r| r.1 >= 2) && (h <= 3 || samples[6..i - 2].iter().any(|r| r.1 >= 2)) {
                    return h;
                }
            }
            NO_BED
        });
        // The toe may encounter the next rise while the instep still has a
        // reachable tread. Finish that step before treating it as a cliff.
        for (side, i) in [1, 5].into_iter().enumerate() {
            if blocked[side] && levels[i] > 0 {
                blocked[side] = false;
                levels[if side == 0 { 0 } else { 6 }] = levels[i];
            }
        }
        levels.sort_unstable();
        // On broad treads ignore the tallest patch. The stride can pile up
        // a few grains in front of one boot without lifting the entire body.
        let level = levels[1] != NO_BED && levels[5] - levels[1] <= 3;
        let height = (levels[5] != NO_BED).then(|| {
            let top = levels[5] as f32;
            let rise = if level {
                0.5 * (levels[3] as f32 + top)
            } else {
                // On a ramp project from the uphill pair to clear the toe.
                let upper = levels[6].min(levels[5] + 4) as f32;
                0.35 * top + 0.65 * upper
            };
            y as f32 + rise * d as f32
        });
        Bed { height, level, cohesive, blocked }
    }

    // A boot can lower onto a nearby tread. A bare ledge with no
    // reachable ground must still drop the actor at full gravity.
    pub(super) fn tread_below(&self, get: &impl Fn(i32, i32) -> Cell) -> bool {
        let [x, y] = self.at.map(|v| v.round() as i32);
        let d = self.d;
        [-TOE_PX, -4, 0, 4, TOE_PX].into_iter().any(|u| {
            (1..=2 * STEP_PX).any(|j| {
                let c = get(x + u * d, y - j * d);
                c.hard || (c.grain && get(x + u * d, y - (j + 1) * d).grain)
            })
        })
    }

    pub(super) fn follow_bed(&mut self, height: f32, travel: f32, dt: f32, get: &impl Fn(i32, i32) -> Cell) {
        let d = self.d as f32;
        let change = height - self.at[1];
        let lift = (travel.abs() * 1.2).min(BED_SPEED_PX_S * dt * d);
        if change <= 0. || lift == 0. {
            return;
        }
        let rise = change.min(lift);
        for i in 1..=rise.ceil() as i32 {
            let next = [self.at[0], self.at[1] + (i as f32).min(rise)];
            if self.shape().hit(next, get).is_some() {
                return;
            }
        }
        self.at[1] += rise;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(r: &mut Runner, ground: impl Fn(i32, i32) -> Cell) {
        r.step(1. / 60., 0.015 / r.d as f32, 9.81, [0.; 2], ground, |_, _, _| {});
    }

    #[test]
    fn only_shallow_loose_faces_allow_wading() {
        for dir in [-1, 1] {
            for (height, cohesion, yields) in [(19, 0., true), (19, 3000., false), (32, 0., false)] {
                let mut r = Runner::new([0., 0.], 1);
                r.input.axis = dir as f32;
                tick(&mut r, |x, y| Cell { hard: y < 0, grain: x * dir >= 10 && (0..height).contains(&y), cohesion_pa: cohesion, ..Cell::default() });
                assert_eq!(r.at[0].abs() > 0., yields, "height {height} cohesion {cohesion}");
            }
        }
    }

    #[test]
    fn a_planted_stride_ignores_alternating_crest_samples() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., 0.], d);
            r.input.axis = 1.;
            let patch = |h| move |_, y| Cell { grain: y < h * d, ..Cell::default() };
            for h in [0, 3, 0, 3, 0, 3] {
                tick(&mut r, patch(h));
                assert_eq!(r.at[1], 0.);
            }
            tick(&mut r, patch(3));
            assert!(r.at[1] > 0.);
            r.input.jump = true;
            tick(&mut r, patch(3));
            assert!(!r.grounded && r.stride_bed.is_none());
        }
    }

    #[test]
    fn a_disappearing_patch_gets_one_sample_only_over_support() {
        for d in [1, 2, 3] {
            for floor in [true, false] {
                let mut r = Runner::new([0., d as f32], d);
                r.input.axis = 1.;
                r.leaving_bank = true;
                r.stride_bed = Some(r.at[1]);
                let ground = |_, y| Cell { hard: floor && y < 0, ..Cell::default() };
                tick(&mut r, ground);
                assert_eq!(r.at[1] == d as f32, floor);
                assert!(r.stride_bed.is_none());
                tick(&mut r, ground);
                assert!(r.at[1] < d as f32);
            }
        }
    }

    #[test]
    fn a_backed_ramp_clears_the_leading_boot_on_contact() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., 0.], d);
            r.input.axis = 1.;
            tick(&mut r, |x, y| Cell { grain: y < if x >= 6 * d { 5 * d } else { 0 }, ..Cell::default() });
            assert!(r.at[1] > 0.);
        }
    }

    #[test]
    fn a_cohesive_rise_is_load_bearing_on_first_contact() {
        let mut r = Runner::new([0., 0.], 1);
        r.input.axis = 1.;
        tick(&mut r, |_, y| Cell { grain: y < 3, cohesion_pa: 3000., ..Cell::default() });
        assert!(r.at[1] > 0. && r.stride_bed.is_none());
    }

    #[test]
    fn one_high_patch_on_level_ground_does_not_lift_the_runner() {
        for d in [1, 2, 3] {
            let r = Runner::new([0., 0.], d);
            let bed = r.bed(&|x, y| Cell { grain: y < 0 || (x >= 10 * d && y < 4 * d), ..Cell::default() });
            assert!(bed.level);
            assert_eq!(bed.height, Some(0.));
        }
    }

    #[test]
    fn supported_steps_work_in_both_directions_at_each_play_scale() {
        for d in [1, 2, 3] {
            for dir in [-1, 1] {
                let scale = d as f32;
                let mut r = Runner::new([0., 0.], d);
                r.input.axis = dir as f32;
                r.input.face = r.input.axis;
                let ground = |x: i32, y: i32| {
                    let height = ((dir * x / d - 14) / 3).clamp(0, 22);
                    Cell { grain: y >= 0 && y < height * d, hard: y < 0, ..Cell::default() }
                };
                for _ in 0..100 {
                    let last = r.at[1];
                    tick(&mut r, ground);
                    assert!((r.at[1] - last).abs() <= 2. * scale);
                }
                assert!(r.at[0].abs() > 110. * scale && (r.at[1] / scale - 22.).abs() < 1.5, "{:?}", r.at);
                r.input.axis = 0.;
                r.input.jump = true;
                tick(&mut r, ground);
                assert!(r.v[1] > 0. && !r.grounded);
            }
        }
    }

    #[test]
    fn a_stride_follows_a_loose_bank_without_a_snap_at_either_end() {
        for d in [1, 2, 3] {
            let scale = d as f32;
            let mut r = Runner::new([0., 0.], d);
            r.input.axis = 1.;
            let mut peak = 0_f32;
            for _ in 0..110 {
                let prev = r.at[1];
                let ground = |x: i32, y: i32| {
                    let height = ((48 - (x / d - 70).abs()) / 3).max(0);
                    Cell { grain: y >= 0 && y < height * d, hard: y < 0, ..Cell::default() }
                };
                r.step(1. / 60., 0.0375 / scale, 9.81, [0.; 2], ground, |_, _, _| {});
                peak = peak.max(r.at[1] / scale);
                assert!((prev - r.at[1]).abs() <= scale, "{d} {prev} {:?}", r.at);
            }
            assert!(peak > 14. && r.at[0] > 150. * scale && r.at[1].abs() < scale);
        }
    }

    #[test]
    fn no_lift_when_still_buried_or_under_a_ceiling() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., 0.], d);
            let roof = 1 + r.shape().pixels.iter().map(|p| p[1]).max().unwrap();
            let ceiling = |_, y| Cell { hard: y >= roof, ..Cell::default() };
            r.follow_bed(5., 0., 1. / 60., &|_, _| Cell::default());
            r.follow_bed(5., 2., 1. / 60., &ceiling);
            assert_eq!(r.at[1], 0.);
            r.input.axis = 1.;
            for _ in 0..30 {
                tick(&mut r, |_, y| Cell { hard: y < 0, grain: y >= 0, ..Cell::default() });
            }
            assert!(r.trapped && r.at[1] <= 0.);
        }
    }

    #[test]
    fn idle_feet_yield_to_incoming_material() {
        let mut r = Runner::new([0., 0.], 1);
        let push = 0.15 * r.mass(0.015);
        for _ in 0..10 {
            r.step(1. / 60., 0.015, 9.81, [push, 0.], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
        }
        assert!(r.at[0] > 1. && r.at[0] < 2. && r.at[1] <= 0.);
    }

    #[test]
    fn walking_off_a_short_loose_bank_does_not_skip_a_stride() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., (23 * d) as f32], d);
            r.input.axis = 1.;
            let mut peak = 0_f32;
            for _ in 0..75 {
                let prev = r.at[1];
                tick(&mut r, |x, y| Cell { grain: x < 18 * d && y < 23 * d && y >= 0, hard: y < 0, ..Cell::default() });
                peak = peak.max((prev - r.at[1]) / d as f32);
            }
            assert!(r.grounded && r.at[1].abs() < d as f32 && peak < 3., "{d} {peak}");
        }
    }

    #[test]
    fn no_suspended_footing_after_loss_of_support() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., 0.], d);
            for _ in 0..180 {
                tick(&mut r, |_, y| Cell { grain: y < 0, ..Cell::default() });
            }
            assert!(r.grounded && r.at[1].abs() < d as f32);
            tick(&mut r, |_, _| Cell::default());
            assert!(!r.grounded && r.v[1] < 0.);
            for _ in 0..12 {
                tick(&mut r, |_, _| Cell::default());
            }
            assert!(r.at[1] < -10. * d as f32);
        }
    }
}
