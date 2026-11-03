//! Streaks and hard edges: lines the look draws that nothing in the world behind it explains.

use super::{Frame, LOOK_PX, Measure, blobs, keep_tall, keep_wide};
use jp_gpu::Kind;

/// Two pixels side by side read as one surface while their luma is this close: a step of 6 in 255 is under what the
/// eye picks out on the dark water, and above the dither between two flats' water colours (2 to 4 measured at rest).
const LUMA_ALIKE: f32 = 6.0;
/// A bar is brighter or darker than both sides by this much: the pale bar in the front's raised water (2026-10-09) is
/// 19 over its sides; 10 keeps a margin under it and over the dither.
const LUMA_BAR: f32 = 10.0;
/// The widest a bar may be and still be a bar rather than a region: 8 look pixels. The pale bar is 6.
const BAR_MAX: usize = 8 * LOOK_PX;
/// A streak runs at least 10 look pixels along its length: texture (grains, caustics, the flats' dither) is random
/// from one look pixel to the next, so ten in a row is a line drawn, not noise.
const STREAK_LEN: usize = 10 * LOOK_PX;
/// A hard edge is a luma step of at least this across one pixel inside one kind: twice the bar's, as a surface's own
/// light changes by up to ~10 across a look pixel on a slope.
const EDGE_LUMA: f32 = 20.0;
/// And sustained down 10 look pixels, as for streaks.
const EDGE_ROWS: usize = 10 * LOOK_PX;
/// Two pixels come from the same place in the world while their depths differ by under a tenth of a flat
/// (`prov.wgsl` stores a fiftieth)...
const DEPTH_SAME: f32 = 0.1;
/// ...and their source columns by at most 2 (a frame pixel steps a look column in three, the ground's grain jitter
/// takes a column or two either way).
const COL_NEAR: u32 = 2;

/// Kinds a streak is not judged in. Drops are scattered by nature; the front's matter and its cracks are the solver's
/// picture drawn as is (cracks have their own measure).
const STREAK_SKIP: [Kind; 3] = [Kind::Spray, Kind::Front, Kind::Crack];
/// Horizontally, the meniscus is a line by design: its lit row, the water's top row and the dark band under it.
const STREAK_SKIP_H: [Kind; 2] = [Kind::Meniscus, Kind::FrontWater];

fn liquid(k: Kind) -> bool {
    matches!(k, Kind::Sea | Kind::Through | Kind::FrontWater)
}

/// A run of alike pixels along a line.
struct Seg {
    a: usize,
    b: usize,
    kind: Kind,
    flat: u32,
    luma: f32,
}

/// The positions along one line (`len` pixels, `at` giving each one's index) in a bar: a run of at most BAR_MAX
/// between two runs of one kind, differing from both in kind, in source flat where its luma differs too, or in luma the
/// same way by LUMA_BAR.
fn line_bars(f: &Frame, len: usize, at: impl Fn(usize) -> usize, skip: &[Kind]) -> Vec<usize> {
    let mut segs: Vec<Seg> = Vec::new();
    for i in 0..len {
        let (p, l) = (f.prov[at(i)], f.luma[at(i)]);
        match segs.last_mut() {
            Some(s) if s.kind == p.kind && s.flat == p.flat && (s.luma - l).abs() <= LUMA_ALIKE => {
                s.luma += (l - s.luma) / (i + 1 - s.a) as f32;
                s.b = i + 1;
            }
            _ => segs.push(Seg { a: i, b: i + 1, kind: p.kind, flat: p.flat, luma: l }),
        }
    }
    let mut out = Vec::new();
    for t in segs.windows(3) {
        let (l, m, r) = (&t[0], &t[1], &t[2]);
        if m.b - m.a > BAR_MAX || l.kind != r.kind || [l.kind, m.kind].iter().any(|k| skip.contains(k)) {
            continue;
        }
        let (dl, dr) = (m.luma - l.luma, m.luma - r.luma);
        let intrusion = m.kind != l.kind;
        let pale = m.kind == l.kind && dl * dr > 0.0 && dl.abs().min(dr.abs()) >= LUMA_BAR;
        // Another flat's strip counts where it shows: two flats' water at one level dither side by side at rest, by
        // design, and alike in luma that is invisible.
        let shows = dl * dr > 0.0 && dl.abs().min(dr.abs()) > LUMA_ALIKE;
        let source = m.kind == l.kind && l.flat == r.flat && m.flat != l.flat && (l.luma - r.luma).abs() <= LUMA_ALIKE && shows;
        if intrusion || pale || source {
            out.extend(m.a..m.b);
        }
    }
    out
}

/// Vertical and horizontal streaks: pixels in a bar across their row (column) for at least STREAK_LEN rows (columns)
/// running. Each: streaks (blobs), pixels, the longest, and where the worst one is (its column, or row).
pub fn streaks(f: &Frame) -> (Measure, Measure) {
    let (w, h) = (f.w, f.h);
    let mut across = vec![false; w * h];
    for y in 0..h {
        line_bars(f, w, |x| y * w + x, &STREAK_SKIP).into_iter().for_each(|x| across[y * w + x] = true);
    }
    let v = keep_tall(&across, w, STREAK_LEN);
    let mut down = vec![false; w * h];
    let skip: Vec<Kind> = STREAK_SKIP.iter().chain(&STREAK_SKIP_H).copied().collect();
    for x in 0..w {
        line_bars(f, h, |y| y * w + x, &skip).into_iter().for_each(|y| down[y * w + x] = true);
    }
    let hz = keep_wide(&down, w, STREAK_LEN);
    let named = |name, mask: Vec<bool>, tall: bool| {
        let b = blobs(&mask, w);
        let len = |b: &super::Blob| if tall { b.tall() } else { b.wide() };
        let worst = b.iter().max_by_key(|b| len(b)).copied().unwrap_or_default();
        let at = if tall { (worst.x0 + worst.x1) / 2 } else { (worst.y0 + worst.y1) / 2 };
        let px = mask.iter().filter(|b| **b).count();
        let values = vec![
            ("count", b.len() as f64),
            ("px", px as f64),
            ("longest", b.iter().map(len).max().unwrap_or(0) as f64),
            (if tall { "worst x" } else { "worst y" }, if b.is_empty() { -1.0 } else { at as f64 }),
        ];
        Measure { name, values, mask: Some(mask) }
    };
    (named("v streaks", v, true), named("h streaks", hz, false))
}

/// Hard edges with no cause, down the frame: a luma step of EDGE_LUMA between two pixels side by side for EDGE_ROWS
/// rows, either inside one liquid kind (water has no cliffs, whatever its source), or inside the seabed or ground with
/// the same source on both sides (same flat, depth and column: nothing in the world steps there); and a liquid beside
/// the sky or background for as long (a wall of water standing in air). Count, pixels, the longest, its column, and the
/// pixels of each cause.
pub fn edges(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut step = vec![false; w * h];
    let mut wall = vec![false; w * h];
    for y in 0..h {
        for x in (0..w.saturating_sub(1)).filter(|&x| f.inside[x] && f.inside[x + 1]) {
            let (i, j) = (y * w + x, y * w + x + 1);
            let (a, b) = (f.prov[i], f.prov[j]);
            let open = |k: Kind| matches!(k, Kind::Sky | Kind::Background);
            if (liquid(a.kind) || a.kind == Kind::Meniscus) && open(b.kind) || (liquid(b.kind) || b.kind == Kind::Meniscus) && open(a.kind) {
                wall[i] = true;
                continue;
            }
            if a.kind != b.kind || (f.luma[i] - f.luma[j]).abs() < EDGE_LUMA {
                continue;
            }
            let same = a.flat == b.flat
                && a.col.abs_diff(b.col) <= COL_NEAR
                && match (a.depth, b.depth) {
                    (Some(p), Some(q)) => (p - q).abs() < DEPTH_SAME,
                    (None, None) => true,
                    _ => false,
                };
            if liquid(a.kind) || matches!(a.kind, Kind::Seabed | Kind::Ground) && same {
                step[i] = true;
            }
        }
    }
    let (step, wall) = (keep_tall(&step, w, EDGE_ROWS), keep_tall(&wall, w, EDGE_ROWS));
    let mask: Vec<bool> = step.iter().zip(&wall).map(|(a, b)| *a || *b).collect();
    let b = blobs(&mask, w);
    let worst = b.iter().max_by_key(|b| b.tall()).copied().unwrap_or_default();
    let count = |m: &[bool]| m.iter().filter(|b| **b).count() as f64;
    let values = vec![
        ("count", b.len() as f64),
        ("px", count(&mask)),
        ("longest", worst.tall() as f64 * f64::from(u8::from(!b.is_empty()))),
        ("worst x", if b.is_empty() { -1.0 } else { worst.x0 as f64 }),
        ("step px", count(&step)),
        ("wall px", count(&wall)),
    ];
    Measure { name: "edges", values, mask: Some(mask) }
}

#[cfg(test)]
mod tests {
    use super::super::synth;
    use super::*;

    /// Through water 120 wide, 60 tall, luma 67, column x / 3.
    fn water(x: usize, _y: usize) -> (Kind, f32, u32, u32, Option<f32>) {
        (Kind::Through, 67.0, 0, (x / 3) as u32, Some(-0.5))
    }

    #[test]
    fn a_planted_pale_bar_is_a_vertical_streak() {
        let f = synth(120, 60, |x, y| {
            let p = water(x, y);
            if (51..69).contains(&x) && (5..55).contains(&y) { (p.0, 86.0, p.2, p.3, p.4) } else { p }
        });
        let (v, hz) = streaks(&f);
        assert_eq!(v.get("count"), Some(1.0));
        assert_eq!(v.get("longest"), Some(50.0));
        assert!((51.0..69.0).contains(&v.get("worst x").unwrap_or(-1.0)));
        assert_eq!(hz.get("count"), Some(0.0));
        let clean = synth(120, 60, water);
        assert_eq!(streaks(&clean).0.get("count"), Some(0.0));
    }

    #[test]
    fn a_short_bar_and_a_wide_band_are_not_streaks() {
        let short = synth(120, 60, |x, y| if (51..69).contains(&x) && (5..20).contains(&y) { (Kind::Through, 86.0, 0, 0, None) } else { water(x, y) });
        assert_eq!(streaks(&short).0.get("count"), Some(0.0));
        let band = synth(120, 60, |x, y| if (20..90).contains(&x) { (Kind::Through, 86.0, 0, 0, None) } else { water(x, y) });
        assert_eq!(streaks(&band).0.get("count"), Some(0.0));
    }

    #[test]
    fn a_column_of_another_flat_and_a_row_of_another_kind_are_streaks() {
        let column = |luma: f32| {
            synth(60, 60, move |x, _| if (30..33).contains(&x) { (Kind::Sea, luma, 2, 10, Some(1.0)) } else { (Kind::Sea, 67.0, 1, (x / 3) as u32, Some(1.0)) })
        };
        assert_eq!(streaks(&column(75.0)).0.get("count"), Some(1.0));
        // Alike in luma it is the flats' dither, unseen.
        assert_eq!(streaks(&column(69.0)).0.get("count"), Some(0.0));
        let row = synth(60, 60, |_, y| if (30..33).contains(&y) { (Kind::Card, 40.0, 1, 0, Some(1.0)) } else { (Kind::Sea, 67.0, 1, 0, Some(1.0)) });
        let (v, hz) = streaks(&row);
        assert_eq!((v.get("count"), hz.get("count")), (Some(0.0), Some(1.0)));
        assert_eq!(hz.get("longest"), Some(60.0));
        // The meniscus's rows are a line by design.
        let men = synth(60, 60, |_, y| if (30..33).contains(&y) { (Kind::FrontWater, 150.0, 0, 0, None) } else { (Kind::Meniscus, 67.0, 0, 0, None) });
        assert_eq!(streaks(&men).1.get("count"), Some(0.0));
    }

    #[test]
    fn a_step_in_water_is_an_edge_and_a_step_in_depth_of_ground_is_not() {
        let f = synth(90, 60, |x, y| {
            let p = water(x, y);
            if x >= 45 && y >= 10 { (p.0, 30.0, p.2, p.3, p.4) } else { p }
        });
        let e = edges(&f);
        assert_eq!(e.get("count"), Some(1.0));
        assert_eq!(e.get("worst x"), Some(44.0));
        assert_eq!(e.get("longest"), Some(50.0));
        // Ground: the step comes with a jump in depth (a nearer ridge), so it has a cause.
        let ridge = synth(90, 60, |x, _| if x >= 45 { (Kind::Ground, 30.0, 0, 15, Some(0.2)) } else { (Kind::Ground, 80.0, 1, 15, Some(1.0)) });
        assert_eq!(edges(&ridge).get("count"), Some(0.0));
        // The same step with one source behind it has none.
        let seam = synth(90, 60, |x, _| (Kind::Ground, if x >= 45 { 30.0 } else { 80.0 }, 1, (x / 3) as u32, Some(1.0)));
        assert_eq!(edges(&seam).get("step px"), Some(60.0));
    }

    #[test]
    fn water_standing_beside_the_sky_is_a_wall() {
        let f = synth(90, 60, |x, y| if x < 45 && y >= 10 { water(x, y) } else { (Kind::Sky, 20.0, 0, 0, None) });
        let e = edges(&f);
        assert_eq!(e.get("wall px"), Some(50.0));
        assert_eq!(e.get("step px"), Some(0.0));
        // A sloping shore: never more than a few rows at one column.
        let shore = synth(90, 60, |x, y| if y >= 10 + x / 2 { water(x, y) } else { (Kind::Sky, 20.0, 0, 0, None) });
        assert_eq!(edges(&shore).get("count"), Some(0.0));
    }
}
