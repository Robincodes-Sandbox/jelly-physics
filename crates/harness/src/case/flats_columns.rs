//! The flats cases' column by column comparisons of the particles with the look's words: the dump (`jp cases --dump`
//! on a flats case), the bed's material, and the look's height over matter at rest.

use super::{columns_of, local, tops, word_f, words, Filter, Sample, MISS_PX, RUN_PX};
use crate::scenes::WALL;

/// Every column of every flat at one sample, as CSV: the particles' top (rows above the inner floor) and whether it
/// is water, beside the look's words for it (height, level, bed, median; rows above the floor, -1 where dry) and
/// whether the look calls its top liquid, the bed's slope (word 9) and the material of the particles' bed, the first run
/// that is not the water (-1 for none). For finding which columns a measure blames and why.
pub fn columns_csv(s: &Sample) -> String {
    let mut out = String::from("flat,col,top_px,top_water,look_h,look_level,look_bed,look_median,look_liquid_top,look_slope,bed_mat\n");
    let w = WALL as f32;
    for f in 0..s.flats {
        let fl = Filter { flat: Some(f), ..Filter::default() };
        let beds = bed_materials(s, &fl);
        for (((c, t), wd), bm) in columns_of(s, &fl).zip(tops(s, &fl)).zip(words(s, &fl)).zip(beds) {
            let (top, wet) = t.map_or((f32::NAN, false), |(y, wet)| (y, wet));
            let level = word_f(wd[2]);
            let level = if level < 0.0 { -1.0 } else { level - w };
            let row = format!(
                "{f},{c},{top},{},{},{level},{},{},{},{},{}\n",
                u8::from(wet),
                wd[0] as f32 - w,
                wd[3] as f32 - w,
                word_f(wd[8]) - w,
                u8::from(wd[1] & 0x0100_0000 != 0),
                word_f(wd[9]),
                bm.map_or(-1, i32::from)
            );
            out.push_str(&row);
        }
    }
    out
}

/// Per column, the material of the first run of particles from the top that is not the water: the bed under a sea.
pub(super) fn bed_materials(s: &Sample, fl: &Filter) -> Vec<Option<u16>> {
    let cols = columns_of(s, fl);
    let mut ys: Vec<Vec<(f32, u16)>> = vec![Vec::new(); cols.len()];
    for (p, m) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let c = x.floor() as i32;
        if Some(f) == fl.flat && cols.contains(&c) && *m != s.water {
            ys[(c - cols.start) as usize].push((y, *m));
        }
    }
    ys.into_iter()
        .map(|mut v| {
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.windows(3).find(|w| w[0].0 - w[2].0 <= RUN_PX).map(|w| w[0].1)
        })
        .collect()
}

/// A grain falling faster than this, m/s, is in flight: `view.wgsl`'s FALL_M_S, under which the look takes it for a
/// heap's surface.
const FALL_M_S: f32 = 0.5;

/// Per column of the flat with particles whose look top is matter, not a liquid, how far the look's height (word 0) stands over the top of the matter not in
/// flight (the first run from the top of particles falling slower than FALL_M_S): the most rows, and the columns over
/// by more than MISS_PX. A pour's stream read as the heap it falls on draws an arch through the depth.
pub(super) fn look_over_rest(s: &Sample, fl: &Filter) -> (f64, f64) {
    if s.surf.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let fl = Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl };
    let cols = columns_of(s, &fl);
    let mut ys: Vec<Vec<f32>> = vec![Vec::new(); cols.len()];
    for (p, _) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let c = x.floor() as i32;
        if Some(f) == fl.flat && cols.contains(&c) && p[3] >= -FALL_M_S {
            ys[(c - cols.start) as usize].push(y);
        }
    }
    let (mut most, mut over) = (0.0f32, 0usize);
    for (mut v, w) in ys.into_iter().zip(words(s, &fl)) {
        v.sort_by(|a, b| b.total_cmp(a));
        let Some(top) = v.windows(3).find(|r| r[0] - r[2] <= RUN_PX).map(|r| r[0].floor() + 1.0) else { continue };
        // A liquid's top is drawn by its smoothed density, a few rows over its particles: matter tops only.
        if w[0] == 0 || w[1] & 0x0100_0000 != 0 {
            continue;
        }
        let d = w[0] as f32 - WALL as f32 - top;
        most = most.max(d);
        over += usize::from(d > MISS_PX);
    }
    (f64::from(most), over as f64)
}
