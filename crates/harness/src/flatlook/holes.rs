//! Holes to the background, cracks in the front's matter, and flicker between two frames at rest.

use super::{Frame, LOOK_PX, Measure, blobs, label};
use jp_gpu::Kind;

/// A crack is a dark streak once its blob runs 3 look pixels along: one look pixel of shade is a gap between grains,
/// three in a line read as a drawn line.
const CRACK_LEN: usize = 3 * LOOK_PX;
/// Sea shimmers between two frames at rest where its luma moves by more than this: 8 in 255 is a visible flicker on
/// the dark water, and over the light's own drift between two ticks at rest.
const SHIMMER: f32 = 8.0;

fn open(k: Kind) -> bool {
    matches!(k, Kind::Sky | Kind::Background | Kind::None)
}

/// Holes: sky, background or nothing that the sky over the frame does not reach (through such pixels, side to side
/// and up and down): an opening in the ground, a heap or the front's matter below the skyline. Pixels, holes, the
/// largest, and the pixels nothing wrote anywhere (`none`, a defect of coverage wherever it is).
pub fn holes(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut reached = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).filter(|&x| open(f.prov[x].kind)).collect();
    stack.iter().for_each(|&i| reached[i] = true);
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let n = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for j in n.into_iter().flatten() {
            if !reached[j] && open(f.prov[j].kind) {
                reached[j] = true;
                stack.push(j);
            }
        }
    }
    let mask: Vec<bool> = (0..w * h).map(|i| open(f.prov[i].kind) && !reached[i] && f.inside[i % w]).collect();
    let b = blobs(&mask, w);
    let none = f.prov.iter().filter(|p| p.kind == Kind::None).count();
    let values = vec![
        ("px", b.iter().map(|b| b.px).sum::<usize>() as f64),
        ("count", b.len() as f64),
        ("largest", b.iter().map(|b| b.px).max().unwrap_or(0) as f64),
        ("none", none as f64),
    ];
    Measure { name: "holes", values, mask: Some(mask) }
}

/// Dark streaks of kind crack in the front's matter: blobs of crack running CRACK_LEN or more along. Streaks, the
/// longest, their pixels, and all crack as a share of the front's matter.
pub fn cracks(f: &Frame) -> Measure {
    let w = f.w;
    let crack: Vec<bool> = f.prov.iter().map(|p| p.kind == Kind::Crack).collect();
    let (blob, at) = label(&crack, w);
    let long = |b: &super::Blob| b.tall().max(b.wide()) >= CRACK_LEN;
    let mask: Vec<bool> = at.iter().map(|&i| blob.get(i).is_some_and(long)).collect();
    let b: Vec<_> = blob.into_iter().filter(long).collect();
    let all = crack.iter().filter(|c| **c).count();
    let front = f.prov.iter().filter(|p| p.kind == Kind::Front).count() + all;
    let values = vec![
        ("count", b.len() as f64),
        ("longest", b.iter().map(|b| b.tall().max(b.wide())).max().unwrap_or(0) as f64),
        ("px", b.iter().map(|b| b.px).sum::<usize>() as f64),
        ("share", all as f64 / front.max(1) as f64),
    ];
    Measure { name: "cracks", values, mask: Some(mask) }
}

/// Flicker between two frames of one scene a tick apart: the share of pixels whose kind changes (drops aside, which
/// move), the share of those changes that are crack appearing or going (cracks redrawn at rest), and in sea in both,
/// the mean luma change and the share moving more than SHIMMER.
pub fn flicker(a: &Frame, b: &Frame) -> Result<Measure, String> {
    if (a.w, a.h) != (b.w, b.h) {
        return Err(format!("flicker: frames {} x {} and {} x {}", a.w, a.h, b.w, b.h));
    }
    let n = a.w * a.h;
    let mut mask = vec![false; n];
    let (mut judged, mut changed, mut cracked, mut sea, mut moved, mut sum) = (0usize, 0usize, 0usize, 0usize, 0usize, 0f64);
    for i in (0..n).filter(|i| a.inside[i % a.w]) {
        let (p, q) = (a.prov[i].kind, b.prov[i].kind);
        if p == Kind::Spray || q == Kind::Spray {
            continue;
        }
        judged += 1;
        if p != q {
            changed += 1;
            cracked += usize::from(p == Kind::Crack || q == Kind::Crack);
            mask[i] = true;
        } else if p == Kind::Sea {
            let d = (a.luma[i] - b.luma[i]).abs();
            sea += 1;
            sum += f64::from(d);
            if d > SHIMMER {
                moved += 1;
                mask[i] = true;
            }
        }
    }
    let values = vec![
        ("kind share", changed as f64 / judged.max(1) as f64),
        ("of it crack", cracked as f64 / changed.max(1) as f64),
        ("sea dluma", sum / sea.max(1) as f64),
        ("sea shimmer", moved as f64 / sea.max(1) as f64),
    ];
    Ok(Measure { name: "flicker", values, mask: Some(mask) })
}

#[cfg(test)]
mod tests {
    use super::super::synth;
    use super::*;

    type Px = (Kind, f32, u32, u32, Option<f32>);

    /// Sky over ground from row 20.
    fn land(_x: usize, y: usize) -> Px {
        if y < 20 { (Kind::Sky, 20.0, 0, 0, None) } else { (Kind::Ground, 90.0, 1, 0, Some(1.0)) }
    }

    #[test]
    fn sky_enclosed_by_ground_is_a_hole_and_a_notch_open_to_the_sky_is_not() {
        let f = synth(60, 60, |x, y| if (20..30).contains(&x) && (35..40).contains(&y) { (Kind::Sky, 20.0, 0, 0, None) } else { land(x, y) });
        let m = holes(&f);
        assert_eq!((m.get("px"), m.get("count")), (Some(50.0), Some(1.0)));
        let notch = synth(60, 60, |x, y| if (20..30).contains(&x) && y < 40 { (Kind::Sky, 20.0, 0, 0, None) } else { land(x, y) });
        assert_eq!(holes(&notch).get("px"), Some(0.0));
        let none = synth(60, 60, |x, y| if x == 5 && y == 50 { (Kind::None, 0.0, 0, 0, None) } else { land(x, y) });
        let m = holes(&none);
        assert_eq!((m.get("px"), m.get("none")), (Some(1.0), Some(1.0)));
    }

    #[test]
    fn a_long_crack_is_a_streak_and_a_speck_is_not() {
        let f = synth(60, 60, |x, y| match (x, y) {
            (30..33, 10..40) | (10..13, 50..53) => (Kind::Crack, 30.0, 0, 0, None),
            _ => (Kind::Front, 90.0, 0, 0, None),
        });
        let m = cracks(&f);
        assert_eq!((m.get("count"), m.get("longest"), m.get("px")), (Some(1.0), Some(30.0), Some(90.0)));
        assert!((m.get("share").unwrap_or(0.0) - 99.0 / 3600.0).abs() < 1e-9);
    }

    #[test]
    fn kinds_changing_and_sea_shimmering_are_flicker() {
        let a = synth(20, 20, |_, y| if y < 10 { (Kind::Sky, 20.0, 0, 0, None) } else { (Kind::Sea, 80.0, 1, 0, Some(1.0)) });
        let b = synth(20, 20, |x, y| match (x, y) {
            (_, 0..10) => (Kind::Sky, 20.0, 0, 0, None),
            (0..10, 10) => (Kind::Heap, 80.0, 1, 0, Some(1.0)),
            (0..5, _) => (Kind::Sea, 100.0, 1, 0, Some(1.0)),
            _ => (Kind::Sea, 82.0, 1, 0, Some(1.0)),
        });
        let m = flicker(&a, &b).unwrap_or_else(|e| panic!("{e}"));
        assert!((m.get("kind share").unwrap_or(0.0) - 10.0 / 400.0).abs() < 1e-9);
        assert!((m.get("sea shimmer").unwrap_or(0.0) - 45.0 / 190.0).abs() < 1e-9);
        assert_eq!(m.get("of it crack"), Some(0.0));
        assert!(flicker(&a, &synth(10, 10, land)).is_err());
    }
}
