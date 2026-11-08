//! A lying figure and walls (pixel-game-4#300, docs/plans/figure2.md): the fall turns the whole figure about its feet
//! (figure.rs) and stops at the first lean whose bones would pass into ground or grains standing higher than the box
//! steps, so a figure falling against a wall leans on it rather than lying through it. The get-up starts from the
//! lean it stopped at.
//!
//! POTENTIAL: slide down the wall (the feet kick out as the lean grows), and walls for the get-up: its kneel turns no
//! further than the lean, but the knees come forward and can reach a pixel into a wall the figure fell toward.

use crate::figure::Figure;
use jp_play::{Matter, cell};

/// The step along each bone between the points looked at, as a share of the pixel.
const SAMPLE_SHARE: f32 = 0.5;
/// Halvings in the search for the last clear lean between two: 2^-10 of a tick's turn.
const HALVINGS: u32 = 10;

impl Figure {
    /// Whether the fallen pose leant `theta` about the feet (+ toward +x) puts a bone into matter standing higher
    /// than the box steps up.
    pub(crate) fn walled(&self, m: &impl Matter, theta: f32) -> bool {
        if !theta.is_finite() {
            return false;
        }
        let mut q = self.lying_q(theta);
        self.ch.skeleton.clamp(&mut q);
        let feet = self.ctl.feet_m();
        let poses = self.lying_pose(feet, theta, &q);
        let p = self.pixel_m;
        let floor = feet[1] + (self.ctl.step_px() + 1) as f32 * p;
        let step = SAMPLE_SHARE * p;
        self.ch.skeleton.segments.iter().zip(&poses).any(|(seg, pose)| {
            let n = (seg.length_m / step).ceil().max(1.0) as i32;
            (0..=n).any(|k| {
                let [x, y] = pose.along(seg.length_m * k as f32 / n as f32);
                y > floor && cell(m, (x / p).floor() as i32, (y / p).floor() as i32).kind.solid()
            })
        })
    }

    /// The lean nearest `to` on the way from `from` that puts no bone into the wall: a fall that would pass a wall
    /// within a tick stops on it. Where `from` is in the wall already (the box slid toward it as the figure turned)
    /// the way starts upright instead; where that is too, `from` it stays.
    pub(crate) fn clear_lean(&self, m: &impl Matter, from: f32, to: f32) -> f32 {
        if !(from.is_finite() && to.is_finite()) {
            return from;
        }
        let start = if !self.walled(m, from) {
            from
        } else if !self.walled(m, 0.0) {
            0.0
        } else {
            return from;
        };
        let (mut clear, mut hit) = (start, to);
        for _ in 0..HALVINGS {
            let mid = 0.5 * (clear + hit);
            if self.walled(m, mid) { hit = mid } else { clear = mid }
        }
        clear
    }

    /// A fall stopped on a wall before it leant a pixel (the box flush on it, slid there by the knock as it turned)
    /// turns the other way from there, from rest, where that way is clear: the wall gives the fall back and gravity
    /// takes it, rather than a figure lying upright. Whether it did.
    pub(crate) fn rebound(&mut self, m: &impl Matter) -> bool {
        let away = -self.side * self.pixel_m / self.com_m;
        if !away.is_finite() || (self.theta * self.com_m).abs() >= self.pixel_m {
            return false;
        }
        self.side = -self.side;
        if self.walled(m, away) {
            self.side = -self.side;
            return false;
        }
        (self.theta, self.omega) = (away, 0.0);
        true
    }
}
