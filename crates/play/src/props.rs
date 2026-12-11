//! Placeable sandbox props. Their assemblies are built from the same masks as the rigid solver.

use jp_bodies::Mask;
use jp_materials::MaterialId;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Crate,
    Barrel,
}

#[derive(Deserialize)]
pub struct PropSpec {
    width_play_px: i32,
    wall_play_px: i32,
    crate_strength_pa: f32,
}

impl PropSpec {
    pub fn builtin() -> Result<Self, toml::de::Error> {
        toml::from_str(include_str!("../../../data/props.toml"))
    }

    pub fn mask(&self, kind: PropKind, density: i32, material: MaterialId, band: MaterialId) -> Mask {
        let w = self.width_play_px * density;
        let t = self.wall_play_px * density;
        let r = w as f32 * 0.5;
        let mut mask = Mask::filled(w, w, material, |x, y| ((x * 29 + y * 47) & 255) as u8);
        for y in 0..w {
            for x in 0..w {
                let at = (y * w + x) as usize;
                let dx = x as f32 + 0.5 - r;
                let dy = y as f32 + 0.5 - r;
                let rim = dx.hypot(dy);
                mask.material[at] = match kind {
                    PropKind::Crate if x < t || y < t || x >= w - t || y >= w - t => material.0,
                    PropKind::Barrel if (r - t as f32..=r).contains(&rim) => {
                        if dy.abs() < 0.5 * t as f32 {
                            band.0
                        } else {
                            material.0
                        }
                    }
                    _ => 0,
                };
            }
        }
        mask
    }

    /// A section of wall, one slice thick, under the strongest compressive load during this step.
    pub fn breaks(&self, force_n: f32, across_px: i32, pixel_m: f32) -> bool {
        force_n > self.crate_strength_pa * across_px as f32 * pixel_m * pixel_m
    }

    pub fn board(&self, x: i32, y: i32, w: i32, h: i32, density: i32) -> usize {
        let t = self.wall_play_px * density;
        if y < t {
            0
        } else if y >= h - t {
            1
        } else if x < w / 2 {
            2
        } else {
            3
        }
    }
}
