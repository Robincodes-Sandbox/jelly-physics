//! The flats cases' column dump (`jp cases --dump` on a flats case): per flat and column, what the particles hold
//! against what the look's words say.

use super::{columns_of, local, tops, word_f, words, Filter, Sample, RUN_PX};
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
