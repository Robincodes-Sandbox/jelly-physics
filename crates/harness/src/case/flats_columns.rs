//! The flats cases' column by column comparisons of the particles with the look's words: the dump (`jp cases --dump`
//! on a flats case), the bed's material, and the look's height over matter at rest.

use super::{Filter, MISS_PX, RUN_PX, Sample, columns_of, levels, local, median_spread, tops, weight, word_f, words};
use crate::scenes::WALL;

/// Every column of every flat at one sample, as CSV: the particles' top (rows above the inner floor) and whether it
/// is water, beside the look's words for it (height, level, bed, median; rows above the floor, -1 where dry) and
/// whether the look calls its top liquid, the bed's slope (word 9), the material of the particles' bed, the first run
/// that is not the water (-1 for none), and the top of the particles not in flight. For finding which columns a measure
/// blames and why.
pub fn columns_csv(s: &Sample) -> String {
    let mut out = String::from("flat,col,top_px,top_water,look_h,look_level,look_bed,look_median,look_liquid_top,look_slope,bed_mat,rest_top\n");
    let w = WALL as f32;
    for f in 0..s.flats {
        let fl = Filter { flat: Some(f), ..Filter::default() };
        let beds = bed_materials(s, &fl);
        let rest = rest_tops(s, &fl);
        for ((((c, t), wd), bm), rt) in columns_of(s, &fl).zip(tops(s, &fl)).zip(words(s, &fl)).zip(beds).zip(rest) {
            let (top, wet) = t.unwrap_or((f32::NAN, false));
            let level = word_f(wd[2]);
            let level = if level < 0.0 { -1.0 } else { level - w };
            let row = format!(
                "{f},{c},{top},{},{},{level},{},{},{},{},{},{}\n",
                u8::from(wet),
                wd[0] as f32 - w,
                wd[3] as f32 - w,
                word_f(wd[8]) - w,
                u8::from(wd[1] & 0x0100_0000 != 0),
                word_f(wd[9]),
                bm.map_or(-1, i32::from),
                rt.map_or(f32::NAN, |r| r.0)
            );
            out.push_str(&row);
        }
    }
    out
}

/// Per column, the material of the first run of particles from the top that is not the water and not in flight: the bed
/// under a sea.
pub(super) fn bed_materials(s: &Sample, fl: &Filter) -> Vec<Option<u16>> {
    let cols = columns_of(s, fl);
    let mut ys: Vec<Vec<(f32, u16)>> = vec![Vec::new(); cols.len()];
    for (p, m) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let c = x.floor() as i32;
        if Some(f) == fl.flat && cols.contains(&c) && *m != s.water && p[3] >= -FALL_M_S {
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

/// Rows a loose heap's top grains stand over its median: gravel's measured 9 at rest.
const UNDER_PX: f32 = 10.0;

/// Per column of the flat whose look top is matter, not a liquid, the look's height (word 0) against the top of the
/// matter not in flight (the first run from the top of particles falling slower than FALL_M_S, not the water): the most
/// rows over and the columns over by more than MISS_PX; then, by the bed's median (word 8, the ground as drawn), the
/// most rows under and the columns under by more than UNDER_PX. Over: a pour's stream read as the heap it falls on
/// draws an arch through the depth. Under: matter at rest left out of the surface, the heap under a stream dropped with
/// it; a loose heap's top grains stand a few rows over its median and are drawn as grains, so only a deeper miss counts.
pub(super) fn look_rest(s: &Sample, fl: &Filter) -> [f64; 4] {
    if s.surf.is_empty() {
        return [f64::NAN; 4];
    }
    let fl = Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl };
    let (mut most, mut over, mut least, mut under) = (0.0f32, 0usize, 0.0f32, 0usize);
    for (top, w) in rest_tops(s, &fl).into_iter().zip(words(s, &fl)) {
        let Some((top, m)) = top else { continue };
        // A liquid's top is drawn by its smoothed density, a few rows over its particles: matter tops only.
        if m == s.water || w[1] & 0x0100_0000 != 0 {
            continue;
        }
        let d = w[0] as f32 - WALL as f32 - top;
        most = most.max(d);
        over += usize::from(d > MISS_PX);
        let u = top - (word_f(w[8]) - WALL as f32).max(0.0);
        least = least.max(u);
        under += usize::from(u > UNDER_PX);
    }
    [f64::from(most), over as f64, f64::from(least), under as f64]
}

/// Per column of the filter's flat, the top of the particles not in flight and its material: the first run from the
/// top of particles falling slower than FALL_M_S, rows above the inner floor; None where there is no run.
fn rest_tops(s: &Sample, fl: &Filter) -> Vec<Option<(f32, u16)>> {
    let cols = columns_of(s, fl);
    let mut ys: Vec<Vec<(f32, u16)>> = vec![Vec::new(); cols.len()];
    for (p, m) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let c = x.floor() as i32;
        if Some(f) == fl.flat && cols.contains(&c) && p[3] >= -FALL_M_S {
            ys[(c - cols.start) as usize].push((y, *m));
        }
    }
    ys.into_iter()
        .map(|mut v| {
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.windows(3).find(|r| r[0].0 - r[2].0 <= RUN_PX).map(|r| (r[0].0.floor() + 1.0, r[0].1))
        })
        .collect()
}

/// The air under the flat's surface in the region (ADR 0050 stage C, "the hollow"): per column, the cells from its
/// inner floor up to its surface (`tops`) with no particle of the flat in them, in gaps of at least RUN_PX cells, in front
/// pixels (a cell behind stands for `WORLD`^2 of them). A gap shorter than the surface's run is a moving liquid's
/// porosity: a block let go opens 460 single cells in 0.1 s with no air under it. A wave as wide as the box leaves a hollow under itself that open water fills from the sides;
/// crossing in depth is how the flats fill it. With it, the cells from the floors to the surfaces: the air
/// as a share of what stands under the surface, fair between a front that keeps its water and one that drains.
pub(super) fn hollow(s: &Sample, fl: &Filter) -> (f64, f64) {
    let flat = fl.flat.unwrap_or(0);
    let fl = Filter { flat: Some(flat), ..*fl };
    let cols = columns_of(s, &fl);
    let rows = s.stride.max(1) as usize;
    let mut full = vec![false; cols.len() * rows];
    for (p, _) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let (c, r) = (x.floor() as i32, y.floor() as i32);
        if f == flat && cols.contains(&c) && (0..rows as i32).contains(&r) {
            full[(c - cols.start) as usize * rows + r as usize] = true;
        }
    }
    let (mut air, mut under) = (0usize, 0usize);
    for (i, t) in tops(s, &fl).into_iter().enumerate() {
        let Some((top, _)) = t else { continue };
        let n = (top.max(0.0) as usize).min(rows);
        under += n;
        let mut gap = 0usize;
        for f in full[i * rows..i * rows + n].iter().chain([&true]) {
            if *f {
                air += if gap >= RUN_PX as usize { gap } else { 0 };
                gap = 0;
            } else {
                gap += 1;
            }
        }
    }
    (air as f64 * weight(flat), under as f64 * weight(flat))
}

/// Particles a grid pixel among the filter's: the `q` quantile over pixels holding any. At rest a pixel holds one; a
/// pour that packs matter faster than the overfill solve spreads it shows here (bug 26). Only matter in the grid: over the
/// band's top it is in flight, which no solve spreads (ADR 0078).
pub(super) fn pack(s: &Sample, fl: &Filter, q: f64) -> f64 {
    let mut n = std::collections::HashMap::<(i32, i32), u32>::new();
    for (k, _) in super::chosen_at(s, fl) {
        let p = s.parts[k].0;
        if p[1] >= s.band_top_m {
            continue;
        }
        let key = ((p[0] / s.pixel_m).floor() as i32, (p[1] / s.pixel_m).floor() as i32);
        *n.entry(key).or_default() += 1;
    }
    let mut v: Vec<u32> = n.into_values().collect();
    v.sort_unstable();
    v.get(((v.len() as f64 - 1.0) * q).round() as usize).map_or(f64::NAN, |&c| f64::from(c))
}

/// Rows over the flat's sea a falling block's or a splash's look may stand: a wave's crest, and a liquid's top drawn by
/// its smoothed density a few rows over its particles.
const AIR_PX: f32 = 8.0;

/// In the filter's region, the look's height (word 0) against the flat's sea level (`level_px` over the whole flat): the
/// most rows over and the columns over by more than AIR_PX. Matter in the air (a block let go, a pour's first blob, a
/// splash's jet) taken for the surface stands the column up to it as a tower over the sea (bug 30). Not the particles'
/// top: the sea's top moves down faster than a heap's at rest under a block coming in.
pub(super) fn look_air(s: &Sample, fl: &Filter) -> [f64; 2] {
    if s.surf.is_empty() {
        return [f64::NAN; 2];
    }
    let flat = Filter { flat: Some(fl.flat.unwrap_or(0)), region: None, ..*fl };
    let sea = median_spread(levels(s, &flat)).0 as f32;
    let fl = Filter { region: fl.region, ..flat };
    let (mut most, mut over) = (0.0f32, 0usize);
    for w in words(s, &fl).filter(|w| w[0] != 0) {
        let d = w[0] as f32 - WALL as f32 - sea;
        most = most.max(d);
        over += usize::from(d > AIR_PX);
    }
    [f64::from(most), over as f64]
}
