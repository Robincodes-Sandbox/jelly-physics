//! The matter's push on a figure over a tick, split three ways (pixel-game-4#300, ADR 0117): what the box is given,
//! what the ground under it bears already, and what goes back to the matter round it. The three add up to the push,
//! so matter and figure together keep their momentum. Used by the viewer's figure and world glue
//! (crates/webgpu/src/figure_world.rs).

use jp_base::dmath::sqrt;

/// A tick's matter push on the figure: held on the box as a force over the tick, N; borne by the ground, N s; spare,
/// N s, for the matter round the box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub force_n: [f32; 2],
    pub borne_ns: [f32; 2],
    pub spare_ns: [f32; 2],
}

/// `v` cut to size `most` along itself where it is longer; nothing for a vector or bound that is not finite.
pub fn bounded(v: [f32; 2], most: f32) -> [f32; 2] {
    let size = sqrt(v[0] * v[0] + v[1] * v[1]);
    if !(size.is_finite() && most.is_finite()) {
        return [0.0, 0.0];
    }
    if size <= most { v } else { [v[0] * most / size, v[1] * most / size] }
}

/// Push `push_ns` over a tick `dt` on a box `grounded` or not, on ground whose `loose` share (0 to 1) is grains, the
/// most a tick may hold `most_ns`, the box's weight over the tick `weight_ns`. On the ground the vertical share is
/// support the box has from the ground already (the puppet's feet meeting the grains they stand on, as the pressure
/// solve sees them): borne. Sideways the loose share of it is borne too, the grains' friction on the feet, which the
/// walk has. Off it the matter can float the box but not throw it: upward, at most the weight is held, which a figure
/// as dense as water is given when under it. The rest sideways and all of it down is held, to `most_ns`. What is not
/// held or borne is spare.
pub fn split(push_ns: [f32; 2], grounded: bool, loose: f32, most_ns: f32, weight_ns: f32, dt: f32) -> Held {
    let j = bounded(push_ns, most_ns);
    let ground = if grounded && loose.is_finite() { loose.clamp(0.0, 1.0) } else { 0.0 };
    let (held, borne) = if grounded { ([j[0] * (1.0 - ground), 0.0], [j[0] * ground, j[1]]) } else { ([j[0], j[1].min(weight_ns)], [0.0, 0.0]) };
    let spare = if push_ns[0].is_finite() && push_ns[1].is_finite() { [push_ns[0] - held[0] - borne[0], push_ns[1] - held[1] - borne[1]] } else { [0.0, 0.0] };
    Held { force_n: [held[0] / dt, held[1] / dt], borne_ns: borne, spare_ns: spare }
}

#[cfg(test)]
mod tests {
    use super::{Held, bounded, split};

    const DT: f32 = 1.0 / 60.0;

    fn sum(h: Held) -> [f32; 2] {
        [h.force_n[0] * DT + h.borne_ns[0] + h.spare_ns[0], h.force_n[1] * DT + h.borne_ns[1] + h.spare_ns[1]]
    }

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
    }

    #[test]
    fn a_push_past_the_bound_keeps_its_direction_at_the_bound() {
        assert_eq!(bounded([3.0, 4.0], 10.0), [3.0, 4.0]);
        let b = bounded([30.0, 40.0], 10.0);
        assert!(close(b, [6.0, 8.0]));
        assert_eq!(bounded([f32::NAN, 1.0], 10.0), [0.0, 0.0]);
    }

    #[test]
    fn the_push_is_held_borne_or_spare_and_adds_up() {
        // On the ground the vertical push is borne; sideways is held.
        let h = split([0.1, 0.3], true, 0.0, 7.0, 0.19, DT);
        assert!(close([h.force_n[0] * DT, h.force_n[1] * DT], [0.1, 0.0]) && close(h.borne_ns, [0.0, 0.3]));
        assert!(close(sum(h), [0.1, 0.3]));
        // On grains, sideways is borne in the loose share.
        let h = split([0.2, 0.3], true, 0.75, 7.0, 0.19, DT);
        assert!(close([h.force_n[0] * DT, h.force_n[1] * DT], [0.05, 0.0]) && close(h.borne_ns, [0.15, 0.3]));
        assert!(close(sum(h), [0.2, 0.3]));
        // Off it, lift up to the weight is held and the rest is spare; down is held.
        let h = split([0.0, 0.5], false, 1.0, 7.0, 0.19, DT);
        assert!(close([0.0, h.force_n[1] * DT], [0.0, 0.19]) && close(h.spare_ns, [0.0, 0.31]) && close(sum(h), [0.0, 0.5]));
        let h = split([0.0, -0.5], false, 1.0, 7.0, 0.19, DT);
        assert!(close([0.0, h.force_n[1] * DT], [0.0, -0.5]) && h.spare_ns == [0.0, 0.0]);
        // Past the bound, the excess is spare too; a push that is not finite is nothing.
        let h = split([30.0, 0.0], true, 0.0, 7.0, 0.19, DT);
        assert!(close([h.force_n[0] * DT, 0.0], [7.0, 0.0]) && close(sum(h), [30.0, 0.0]));
        assert_eq!(split([f32::NAN, 0.0], false, 0.0, 7.0, 0.19, DT), Held::default());
    }
}
