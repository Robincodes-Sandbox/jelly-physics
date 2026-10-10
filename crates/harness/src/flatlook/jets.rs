//! A pour's jet as drawn against its particles (bug 17): above the sea, the front's water at the glass is the
//! particles' own picture, so a run of drawn matter round it wider than it is the look giving the stream a width the
//! particles do not have.

use super::{Frame, Measure, LOOK_PX};
use jp_gpu::Kind;

/// The jet's width as drawn against its particles', row by row above the sea's top: in each row, every run of drawn
/// pixels (not sky, background, spray or none) holding the front's water picture, its length less that picture's
/// pixels in it. The sea's top is the first row down where the sea or water seen through spans an eighth of the
/// picture; rows within `CLEAR` of it are left out, where a splash's crest meets the jet's foot and the sea is rightly
/// wider than the stream. A jet drawn as its particles is 0 over; one drawn as a sea column or a slab through the flat's
/// depth is its width over (bug 17: a slab or trumpet with a lit top, a few pixels of stream inside). Rows over by more
/// than `SLACK`, the most over and its row, the widest jet picture, the sea's top.
pub fn jet_width(f: &Frame) -> Measure {
    const SLACK: usize = 2 * LOOK_PX;
    const CLEAR: usize = 24 * LOOK_PX;
    let (w, h) = (f.w, f.h);
    let inside = f.inside.iter().filter(|b| **b).count().max(1);
    let sea = |y: usize| (0..w).filter(|&x| matches!(f.kind(x, y), Kind::Sea | Kind::Through)).count() * 8 >= inside;
    let top = (0..h).find(|&y| sea(y)).unwrap_or(h);
    let air = |k: Kind| matches!(k, Kind::Sky | Kind::Background | Kind::Spray | Kind::None);
    let mut mask = vec![false; w * h];
    let (mut rows, mut over, mut at, mut jet) = (0usize, 0usize, -1.0, 0usize);
    for y in 0..top.saturating_sub(CLEAR) {
        let mut x = 0;
        let mut worst = 0;
        while x < w {
            if !f.inside[x] || air(f.kind(x, y)) {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < w && f.inside[x] && !air(f.kind(x, y)) {
                x += 1;
            }
            let water = (x0..x).filter(|&c| f.kind(c, y) == Kind::FrontWater).count();
            if water == 0 {
                continue;
            }
            jet = jet.max(water);
            let d = x - x0 - water;
            if d > SLACK {
                (x0..x).filter(|&c| f.kind(c, y) != Kind::FrontWater).for_each(|c| mask[y * w + c] = true);
            }
            worst = worst.max(d);
        }
        rows += usize::from(worst > SLACK);
        if worst > over {
            (over, at) = (worst, y as f64);
        }
    }
    let values = vec![("rows", rows as f64), ("over", over as f64), ("row", at), ("jet px", jet as f64), ("sea row", top as f64)];
    Measure { name: "jet width", values, mask: Some(mask) }
}
