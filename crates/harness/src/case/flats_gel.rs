//! Flats measures for gels (ADR 0100): the clumps a hose lets out and the lumps a block breaks into, as connected
//! pieces of the chosen particles' pixels, and a body's height and width, for a block that stands or a blob that
//! spreads.

use super::flats_measure::{Filter, Sample, chosen_at};

/// A lump has at least this many pixels: a stray particle or two shaken off is not one.
const LUMP_MIN: usize = 4;

pub const NAMES: &[(&str, &str)] = &[
    ("lumps", ""),
    ("lump_px_max", "px"),
    ("lump_px_mean", "px"),
    ("lump_spacing_px", "px"),
    ("height_px", "px"),
    ("width_px", "px"),
    ("pieces", ""),
    ("piece_share", ""),
];

/// The measures that need the particles' pieces read back.
pub const BEANS: &[&str] = &["pieces", "piece_share"];

/// One measure of one sample; None when `name` is not a gel measure.
pub fn take(name: &str, s: &Sample, fl: &Filter) -> Option<f64> {
    Some(match name {
        "lumps" => lumps(s, fl).len() as f64,
        "lump_px_max" => lumps(s, fl).iter().map(|l| l.0).max().map_or(0.0, |n| n as f64),
        "lump_px_mean" => {
            let l = lumps(s, fl);
            if l.is_empty() { f64::NAN } else { l.iter().map(|l| l.0 as f64).sum::<f64>() / l.len() as f64 }
        }
        "lump_spacing_px" => spacing(&lumps(s, fl)),
        "height_px" => extent(s, fl, 1),
        "width_px" => extent(s, fl, 0),
        "pieces" => {
            let mut ids: Vec<u32> = chosen_at(s, fl).filter_map(|(k, _)| s.beans.get(k).copied().filter(|&b| b != 0)).collect();
            ids.sort_unstable();
            ids.dedup();
            ids.len() as f64
        }
        "piece_share" => {
            let (n, held) = chosen_at(s, fl).fold((0usize, 0usize), |(n, h), (k, _)| (n + 1, h + usize::from(s.beans.get(k).is_some_and(|&b| b != 0))));
            if n > 0 { held as f64 / n as f64 } else { f64::NAN }
        }
        _ => return None,
    })
}

/// The 2nd to 98th percentile extent of the chosen particles along x (0) or y (1), pixels, plus one: a block's own
/// width or height, a grain or two thrown off not counting.
fn extent(s: &Sample, fl: &Filter, axis: usize) -> f64 {
    let mut v: Vec<f32> = chosen_at(s, fl).map(|(_, c)| if axis == 0 { c.1 } else { c.2 }).filter(|v| v.is_finite()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    f64::from(at(0.98) - at(0.02)) + 1.0
}

/// The chosen particles' pixels, eight-connected, as lumps of at least `LUMP_MIN`: each one's pixel count and centre.
fn lumps(s: &Sample, fl: &Filter) -> Vec<(usize, [f64; 2])> {
    let mut px: Vec<(i32, i32)> = chosen_at(s, fl).map(|(_, c)| (c.1.floor() as i32, c.2.floor() as i32)).collect();
    px.sort_unstable();
    px.dedup();
    let mut seen = vec![false; px.len()];
    let find = |q: (i32, i32)| px.binary_search(&q).ok();
    let mut out = Vec::new();
    for start in 0..px.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut n, mut sx, mut sy) = (0usize, 0.0f64, 0.0f64);
        while let Some(i) = stack.pop() {
            let (x, y) = px[i];
            n += 1;
            sx += f64::from(x);
            sy += f64::from(y);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                if let Some(j) = find((x + dx, y + dy))
                    && !seen[j]
                {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if n >= LUMP_MIN {
            out.push((n, [sx / n as f64, sy / n as f64]));
        }
    }
    out
}

/// The median distance from each lump's centre to its nearest neighbour's, pixels; NaN for fewer than two.
fn spacing(l: &[(usize, [f64; 2])]) -> f64 {
    if l.len() < 2 {
        return f64::NAN;
    }
    let mut d: Vec<f64> = l
        .iter()
        .enumerate()
        .map(|(i, a)| l.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| (a.1[0] - b.1[0]).hypot(a.1[1] - b.1[1])).fold(f64::MAX, f64::min))
        .collect();
    d.sort_by(f64::total_cmp);
    d[d.len() / 2]
}
