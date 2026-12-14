//! Sample a load-bearing patch at the scale of a boot, independently of which foot the sprite has raised.
use super::{Cell, Runner};

const STEP_PX: i32 = 7;
const TOE_PX: i32 = 11;
const NO_BED: i32 = -100;

#[derive(Default)]
pub(super) struct Bed {
    pub height: Option<f32>,
    pub level: bool,
    pub blocked: [bool; 2],
}

impl Runner {
    pub(super) fn bed(&self, get: &impl Fn(i32, i32) -> Cell) -> Bed {
        let [x, y] = self.at.map(|v| v.round() as i32);
        let d = self.d;
        let row = |u: i32, h: i32| {
            let mut grain = 0;
            let mut backed = 0;
            for i in -1..=1 {
                let c = get(x + (u + i) * d, y + h * d - 1);
                grain += i32::from(c.grain);
                backed += i32::from(c.grain || c.hard);
            }
            (grain, backed)
        };
        let mut blocked = [false; 2];
        let mut levels = [-TOE_PX, -8, -4, 0, 4, 8, TOE_PX].map(|u| {
            // A tall face cannot be climbed one step each tick. Require a crest
            // within reach, with filled rows supporting it from below.
            let mut samples = [(0, 0); 17];
            for (i, sample) in samples.iter_mut().enumerate() {
                *sample = row(u, i as i32 - 6);
            }
            if samples[14..].iter().all(|r| r.0 >= 2) {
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
        // Two patches must agree that the support exists. Project from the
        // uphill pair so a foot reaches a ramp before the torso touches it.
        let height = (levels[5] != NO_BED).then(|| {
            let top = levels[5] as f32;
            let upper = levels[6].min(levels[5] + 4) as f32;
            y as f32 + (0.35 * top + 0.65 * upper) * d as f32
        });
        // Filter a flickering top row only on broad treads. Keep the toe
        // response on ramps, where suppressing a small rise buries the foot.
        let level = levels[1] != NO_BED && levels[5] - levels[1] <= 3;
        Bed { height, level, blocked }
    }

    pub(super) fn follow_bed(&mut self, height: f32, travel: f32, get: &impl Fn(i32, i32) -> Cell) {
        let d = self.d as f32;
        let change = height - self.at[1];
        let lift = (travel.abs() * 1.2).min(1.8 * d);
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
    fn no_lift_when_still_buried_or_under_a_ceiling() {
        for d in [1, 2, 3] {
            let mut r = Runner::new([0., 0.], d);
            let roof = 1 + r.shape().pixels.iter().map(|p| p[1]).max().unwrap();
            let ceiling = |_, y| Cell { hard: y >= roof, ..Cell::default() };
            r.follow_bed(5., 0., &|_, _| Cell::default());
            r.follow_bed(5., 2., &ceiling);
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
