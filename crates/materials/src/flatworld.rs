//! Flatworld (pixel-game-4#215, ADR 0138): the slab stands for a world as deep as `world_depth_m`, and a local
//! disturbance in its liquid loses the energy a 3D ring would carry out of the plane.

use serde::Deserialize;

use crate::Settings;

/// ADR 0139. Project how much of the world a body occupies onto connected pressure
/// cells. Both half-depth masks displace half of a complete tile. The open fraction
/// represents front and back together, with a shorter lateral pitch for tall cores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyDepth {
    #[default]
    Full,
    HalfWide,
    HalfTall,
    /// Discrete contact over the foot probes, a continuous half section above (ADR 0155).
    Standing {
        contact_px: i32,
    },
}

impl BodyDepth {
    /// Coordinates in two-play-pixel cells. Anchor to the grid, so a moving
    /// body only displaces matter at its leading edge.
    pub fn blocks(self, x: i32, y: i32) -> bool {
        match self {
            Self::Full => true,
            Self::HalfWide | Self::Standing { .. } => x % 8 >= 2 && y % 6 >= 2,
            // Centre the horizontal opening on the tile seam. This shares
            // the shallowest crossing between adjacent rows of cores.
            Self::HalfTall => x % 6 >= 2 && (1..7).contains(&(y % 8)),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FlatworldSettings {
    /// Liquid motion under pressure, away from the source of its disturbance, loses energy at c_g / r until the ring
    /// would reach the world's front and back (r = depth / 2): the slice's share of a cylindrical wave (Lamb 1932,
    /// art. 255-256; Heller and Spinneken 2015). Off, the slab keeps every joule, the 2D flume.
    pub on: bool,
}

impl Settings {
    /// One playable plane. Leave the calibration scenes and multi-flat experiment alone.
    pub fn sandbox_depth(&mut self) {
        self.flatworld.on = true;
        self.matter.body_load = true;
        self.matter.bearing_lock = true;
        self.matter.body_friction = true;
    }

    /// How deep the world is into the screen, m: `air.depth_m` when set, else the world's height (Robin, 4 Nov,
    /// #154: "the world is a 3D box as deep as it is tall"). `ny_cells` is the grid's height in two-pixel cells.
    pub fn world_depth_m(&self, ny_cells: u32) -> f32 {
        if self.air.depth_m > 0.0 { self.air.depth_m } else { ny_cells as f32 * 2.0 * self.pixel_size_m }
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyDepth, Settings};

    #[test]
    fn half_depth_keeps_connected_passages_in_both_axes() {
        for (mask, w, h) in [(BodyDepth::HalfWide, 8, 6), (BodyDepth::HalfTall, 6, 8)] {
            let cells = (0..w).flat_map(|x| (0..h).map(move |y| (x, y)));
            assert_eq!(cells.clone().filter(|&(x, y)| mask.blocks(x, y)).count() as i32, w * h / 2);
            assert!(cells.clone().all(|(x, y)| BodyDepth::Full.blocks(x, y)));
            assert!(cells.filter(|&(x, y)| !mask.blocks(x, y)).all(|(x, y)| { (0..h).all(|j| !mask.blocks(x, j)) || (0..w).all(|i| !mask.blocks(i, y)) }));
        }
    }

    #[test]
    fn the_world_is_as_deep_as_it_is_tall_unless_told() {
        let mut s = Settings::builtin().unwrap();
        s.air.depth_m = 0.0;
        assert!((s.world_depth_m(100) - 200.0 * s.pixel_size_m).abs() < 1e-6);
        s.air.depth_m = 2.5;
        assert_eq!(s.world_depth_m(100), 2.5);
    }
}
