//! The hard-edged boxes a landing block left in the front's water (bug 33): the front's water drawn as it is in the
//! sea, and matter at depth drawn darker than the night behind it. And the meniscus at the glass: climbing a slope
//! (bug 32), toothed at rest (bug 34). And slots seen through to the back of the tank under the seabed (bug 18).

use super::{Frame, Measure, LOOK_PX};
use jp_gpu::Kind;

/// The front's water drawn as it is, in a run down a column at least `RUN` tall that does not hang in the air (under
/// the sky, the background or spray, as a stream falling at the glass does): in the sea the front's water is seen
/// through, and drawn opaque in the picture's own colour it is a box. At rest there are none. A landing block's cone,
/// spread over the water's columns at the glass, drew a light-blue box at the bed under it and under the block itself
/// (bug 33). Pores in a bed are a pixel or two. Pixels, columns.
pub fn opaque_water(f: &Frame) -> Measure {
    const RUN: usize = 4 * LOOK_PX;
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    let air = |k: Kind| matches!(k, Kind::Sky | Kind::Background | Kind::Spray | Kind::None);
    for x in (0..w).filter(|&x| f.inside[x]) {
        let mut y = 1;
        while y < h {
            if f.kind(x, y) != Kind::FrontWater || air(f.kind(x, y - 1)) {
                y += 1;
                continue;
            }
            let y0 = y;
            while y < h && f.kind(x, y) == Kind::FrontWater {
                y += 1;
            }
            if y - y0 >= RUN {
                (y0..y).for_each(|r| mask[r * w + x] = true);
            }
        }
    }
    let px = mask.iter().filter(|b| **b).count();
    let cols = (0..w).filter(|&x| (0..h).any(|y| mask[y * w + x])).count();
    Measure { name: "opaque water", values: vec![("px", px as f64), ("cols", cols as f64)], mask: Some(mask) }
}

/// Ground, a heap or the seabed drawn darker than `DARK` luma: below the night's own background and the fog the far
/// flats fade to (luma 22), so it reads as a hole in the scene. Soil in full shadow keeps about 35. A landing block's
/// cone at the glass drew its face to the eye at 0.13 of its colour, a black box beside the block (bug 33). Pixels,
/// columns.
pub fn dark_faces(f: &Frame) -> Measure {
    const DARK: f32 = 20.0;
    let (w, h) = (f.w, f.h);
    let mask: Vec<bool> = (0..w * h)
        .map(|i| f.inside[i % w] && matches!(f.prov[i].kind, Kind::Ground | Kind::Heap | Kind::Seabed) && f.luma[i] < DARK)
        .collect();
    let px = mask.iter().filter(|b| **b).count();
    let cols = (0..w).filter(|&x| (0..h).any(|y| mask[y * w + x])).count();
    Measure { name: "dark faces", values: vec![("px", px as f64), ("cols", cols as f64)], mask: Some(mask) }
}

/// The front's water seen through to the back of the tank (Through) under the seabed in the same column: the bed march
/// fills a column bottom up from the ground at the glass, each bed further back higher in the frame, so the water to the
/// back shows over the beds, never under them. Water the front's picture holds under its ground line, seen through, was
/// left as a slot to the back, as at the island's toe after a pour (bug 18). Pixels, columns.
pub fn slots(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    for x in (0..w).filter(|&x| f.inside[x]) {
        let mut bed = false;
        for y in 0..h {
            match f.kind(x, y) {
                Kind::Through => mask[y * w + x] = bed,
                k => bed = k == Kind::Seabed,
            }
        }
    }
    let px = mask.iter().filter(|b| **b).count();
    let cols = (0..w).filter(|&x| (0..h).any(|y| mask[y * w + x])).count();
    Measure { name: "slots", values: vec![("px", px as f64), ("cols", cols as f64)], mask: Some(mask) }
}

/// The meniscus at the glass climbing over the sea: per column its top meniscus row against the sea's line, the 90th
/// percentile row down of all of them (the lowest tenth may be troughs and a shore's foot), and the columns standing
/// more than CLIMB rows over it. At rest the line is level to a pixel or two; water left on a slope after a splash
/// took each of its columns for a sea at the water's top, and the line ran up the island to the summit (bug 32).
/// Columns, the most rows over.
pub fn meniscus_climb(f: &Frame) -> Measure {
    const CLIMB: usize = 4 * LOOK_PX;
    let (w, h) = (f.w, f.h);
    let tops: Vec<(usize, usize)> = (0..w)
        .filter(|&x| f.inside[x])
        .filter_map(|x| (0..h).find(|&y| f.kind(x, y) == Kind::Meniscus).map(|y| (x, y)))
        .collect();
    let mut mask = vec![false; w * h];
    if tops.is_empty() {
        return Measure { name: "meniscus climb", values: vec![("cols", 0.0), ("max", 0.0)], mask: Some(mask) };
    }
    let mut ys: Vec<usize> = tops.iter().map(|t| t.1).collect();
    ys.sort_unstable();
    let line = ys[(ys.len() * 9 / 10).min(ys.len() - 1)];
    let (mut cols, mut max) = (0usize, 0usize);
    for &(x, y) in &tops {
        if y + CLIMB < line {
            cols += 1;
            max = max.max(line - y);
            (y..line).for_each(|r| mask[r * w + x] = true);
        }
    }
    Measure { name: "meniscus climb", values: vec![("cols", cols as f64), ("max", max as f64)], mask: Some(mask) }
}

/// Teeth in the meniscus at the glass: neighbouring columns both with a meniscus whose top rows differ by a look pixel
/// or more but less than a shore's TOOTH_MAX. At rest the front sea's top has notches a few pixels deep where voids
/// reach it, and the line followed each one, 1 px teeth and steps that moved every 100 ms (bug 34). Steps, the
/// largest in frame rows.
pub fn meniscus_teeth(f: &Frame) -> Measure {
    const TOOTH_MAX: usize = 12 * LOOK_PX;
    let (w, h) = (f.w, f.h);
    let top = |x: usize| (0..h).find(|&y| f.kind(x, y) == Kind::Meniscus);
    let tops: Vec<Option<usize>> = (0..w).map(|x| if f.inside[x] { top(x) } else { None }).collect();
    let mut mask = vec![false; w * h];
    let (mut n, mut max) = (0usize, 0usize);
    for x in 1..w {
        let (Some(a), Some(b)) = (tops[x - 1], tops[x]) else { continue };
        let d = a.abs_diff(b);
        if d >= LOOK_PX && d < TOOTH_MAX {
            n += 1;
            max = max.max(d);
            (a.min(b)..=a.max(b)).for_each(|y| mask[y * w + x] = true);
        }
    }
    Measure { name: "meniscus teeth", values: vec![("steps", n as f64), ("max", max as f64)], mask: Some(mask) }
}

/// Spray over a sea: drops drawn within SEA_NEAR frame pixels of a sea, across or up and down. A back flat's sea at
/// rest held its top rows over the level its surface was drawn at, at shores and where voids notch the top, and the
/// cloud took them for drops in flight: light dots and glints scattered over the back seas with nothing moving (bug
/// 34). At rest there is none. Pixels.
pub fn sea_spray(f: &Frame) -> Measure {
    const SEA_NEAR: usize = 2;
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    for y in 0..h {
        for x in (0..w).filter(|&x| f.inside[x] && f.kind(x, y) == Kind::Spray) {
            let (x0, x1) = (x.saturating_sub(SEA_NEAR), (x + SEA_NEAR).min(w - 1));
            let (y0, y1) = (y.saturating_sub(SEA_NEAR), (y + SEA_NEAR).min(h - 1));
            mask[y * w + x] = (x0..=x1).any(|xx| f.kind(xx, y) == Kind::Sea) || (y0..=y1).any(|yy| f.kind(x, yy) == Kind::Sea);
        }
    }
    let px = mask.iter().filter(|b| **b).count();
    Measure { name: "sea spray", values: vec![("px", px as f64)], mask: Some(mask) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn drops_by_a_sea_are_sea_spray_and_drops_in_the_sky_are_not() {
        let f = synth(20, 20, |x, y| match (x, y) {
            (5, 3) | (15, 15) => (Kind::Spray, 200.0, 1, 0, None),
            (_, 0..=9) => (Kind::Sky, 50.0, 0, 0, None),
            _ => (Kind::Sea, 60.0, 1, 0, None),
        });
        assert_eq!(sea_spray(&f).get("px"), Some(1.0));
    }

    use super::super::synth;
    use super::*;

    #[test]
    fn water_seen_to_the_back_under_the_seabed_is_a_slot() {
        let over = synth(10, 40, |_, y| if y < 20 { (Kind::Through, 30.0, 0, 0, None) } else { (Kind::Seabed, 80.0, 0, 0, Some(0.2)) });
        assert_eq!(slots(&over).get("px"), Some(0.0));
        let slot = synth(10, 40, |x, y| match (x, y) {
            (4..=5, 30..=35) => (Kind::Through, 30.0, 0, 0, None),
            (_, 0..=19) => (Kind::Through, 30.0, 0, 0, None),
            _ => (Kind::Seabed, 80.0, 0, 0, Some(0.2)),
        });
        assert_eq!(slots(&slot).get("px"), Some(12.0));
    }
}
