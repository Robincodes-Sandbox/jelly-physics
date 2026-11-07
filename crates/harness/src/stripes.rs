//! Wet stripes (pixel-game-4#287): how evenly a matter cell's pore liquid sits over its grains. The pore pass hands
//! a cell's units to the grains in it (pore.wgsl, ADR 0109); handed out greedily, a part-filled cell has full grains
//! and dry ones side by side, and the soaked band draws striped. Fed each grain's pixel and saturation S, this counts
//! the dry ones and the spread of S between grains of one cell.

use std::collections::BTreeMap;

/// Pixels a matter cell is across (settings.toml: tile_px 8, four by four cells).
pub const CELL_PX: i32 = 2;

/// Grains read, how many held nothing, and S's spread inside the cells holding two or more of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stripes {
    pub grains: u32,
    pub dry: u32,
    /// Cells with two grains or more.
    pub cells: u32,
    /// The largest max - min of S in one cell, and the mean of it over the cells.
    pub max_spread: f64,
    pub mean_spread: f64,
    /// Cells holding a grain at S 0 beside one at S 0.5 or more: a stripe.
    pub split: u32,
}

impl Stripes {
    /// Dry grains as a share of those read.
    pub fn dry_share(&self) -> f64 {
        f64::from(self.dry) / f64::from(self.grains.max(1))
    }
}

impl std::fmt::Display for Stripes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} of {} grains dry ({:.1}%); S spread in a cell max {:.3}, mean {:.4} over {} cells; {} cells with a dry grain beside one at S >= 0.5",
            self.dry,
            self.grains,
            100.0 * self.dry_share(),
            self.max_spread,
            self.mean_spread,
            self.cells,
            self.split
        )
    }
}

/// The stripes over grains given as (pixel x, pixel y, S).
pub fn stripes(grains: impl IntoIterator<Item = (i32, i32, f64)>) -> Stripes {
    let mut by: BTreeMap<(i32, i32), (f64, f64, u32)> = BTreeMap::new();
    let mut out = Stripes::default();
    for (x, y, s) in grains {
        out.grains += 1;
        out.dry += u32::from(s <= 0.0);
        let e = by.entry((x.div_euclid(CELL_PX), y.div_euclid(CELL_PX))).or_insert((f64::INFINITY, f64::NEG_INFINITY, 0));
        *e = (e.0.min(s), e.1.max(s), e.2 + 1);
    }
    let mut sum = 0.0;
    for &(lo, hi, _) in by.values().filter(|c| c.2 >= 2) {
        out.cells += 1;
        out.max_spread = out.max_spread.max(hi - lo);
        out.split += u32::from(lo <= 0.0 && hi >= 0.5);
        sum += hi - lo;
    }
    out.mean_spread = sum / f64::from(out.cells.max(1));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_cell_of_full_and_dry_grains_is_a_stripe() {
        let s = super::stripes([(0, 0, 1.0), (1, 0, 0.0), (0, 1, 1.0), (1, 1, 0.0), (4, 0, 0.5), (5, 1, 0.5), (8, 8, 0.0)]);
        assert_eq!((s.grains, s.dry, s.cells, s.split), (7, 3, 2, 1));
        assert_eq!(s.max_spread, 1.0);
        assert_eq!(s.mean_spread, 0.5);
    }
}
