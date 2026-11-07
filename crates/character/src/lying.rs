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

impl Figure {
    /// Whether the fallen pose leant `theta` about the feet (+ toward +x) puts a bone into matter standing higher
    /// than the box steps up.
    pub(crate) fn walled(&self, m: &impl Matter, theta: f32) -> bool {
        if !theta.is_finite() {
            return false;
        }
        let (_, q) = self.fallen();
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
}
