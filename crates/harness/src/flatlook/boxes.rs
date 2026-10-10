//! The hard-edged boxes a landing block left in the front's water (bug 33): the front's water drawn as it is under
//! water seen through, and matter at depth drawn darker than the night behind it.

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
