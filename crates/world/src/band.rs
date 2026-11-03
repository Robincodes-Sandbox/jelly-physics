//! The overhead band (ADR 0078): above the top of the world's grid there is no grid. Matter there flies on its own
//! velocity under gravity and a little air drag, keeps its temperature without exchanging heat, and comes back into
//! the grid when it falls through the top edge. Past the ceiling, `screens` heights of the world above that edge, it
//! is gone. Both solvers take their edge from here, so they share one rule.

/// Cells of empty margin the grid keeps around what it holds (jp-matter's grid, jp-gpu's box).
pub const MARGIN: i32 = 4;

/// The band of one world, metres from the region origin, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// The top edge: where the grid's stencil would clamp, a particle above it being in the band.
    pub top_m: f32,
    /// A particle above this is removed.
    pub ceiling_m: f32,
}

impl Band {
    /// For a grid of `ny` cells two pixels high whose bottom row starts at pixel `oy_px`: the edge is the highest
    /// position the stencil reaches without clamping, 2.5 cells under the grid's top.
    pub fn of_grid(oy_px: i32, ny: u32, pixel_size_m: f32, screens: f32) -> Band {
        let h = 2.0 * pixel_size_m;
        let oy = oy_px as f32 * pixel_size_m;
        let span = (ny as f32 - 2.5).max(0.0) * h;
        Band { top_m: oy + span, ceiling_m: oy + span * (1.0 + screens.max(0.0)) }
    }

    /// For the grid the GPU solver lays over terrain spanning pixel rows `y0..=y1`: the same box (jp-gpu's `build`).
    pub fn of_rows(y0: i32, y1: i32, pixel_size_m: f32, screens: f32) -> Band {
        let oy_px = y0.div_euclid(2) * 2 - 2 * MARGIN;
        let ny = ((y1 - oy_px) / 2 + 1 + MARGIN).max(0) as u32;
        Band::of_grid(oy_px, ny, pixel_size_m, screens)
    }

    pub fn holds(&self, y_m: f32) -> bool {
        y_m > self.top_m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_sits_where_the_stencil_clamps() {
        // Rows 0..=99 at 0.1 m: oy -8 px, ny 58 cells, the edge (58 - 2.5) * 0.2 - 0.8 = 10.3 m.
        let b = Band::of_rows(0, 99, 0.1, 2.0);
        assert!((b.top_m - 10.3).abs() < 1e-4, "{b:?}");
        assert!((b.ceiling_m - (10.3 + 2.0 * 11.1)).abs() < 1e-3, "{b:?}");
        assert!(b.holds(10.31) && !b.holds(10.29));
    }
}

#[cfg(test)]
mod split_tests {
    use crate::{Particles, Spawn};
    use jp_materials::MaterialId;

    #[test]
    fn split_and_merge_put_every_particle_back_in_order() {
        let mut p = Particles::default();
        for k in 0..7 {
            let s = Spawn {
                x_m: k as f32,
                y_m: 10.0 * k as f32,
                vx_m_s: 0.0,
                vy_m_s: 0.0,
                mass_kg: 1.0,
                material: MaterialId(1),
                seed: k as u8,
                enthalpy_j_kg: 0.0,
                moisture: 0.0,
            };
            p.push(s);
        }
        let before = p.clone();
        let mask = [false, true, true, false, true, false, false];
        let up = p.split(&mask);
        assert_eq!(up.x_m, vec![1.0, 2.0, 4.0]);
        assert_eq!(p.x_m, vec![0.0, 3.0, 5.0, 6.0]);
        p.merge(up, &mask);
        assert_eq!(p.x_m, before.x_m);
        assert_eq!(p.id, before.id);
        assert_eq!(p.seed, before.seed);
    }
}
