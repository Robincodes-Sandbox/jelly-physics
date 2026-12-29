//! The measures of a flats case (ADR 0059 decision 3), one number each, from one sample of the live GPU path: the
//! particles read back, the 3D look's surface words (`surface.wgsl`) and the run's costs. Pure functions, so they are
//! tested without a GPU.
//!
//! Places are a flat's own play pixels inside its walls, as a case's regions are: (0, 0) the inner bottom-left pixel
//! of that flat, whatever its world scale. Amounts of matter are in front particles: a particle of a flat behind the
//! front stands for `WORLD`^2 of the front's (`flats.rs`), so matter that crosses keeps its count.

use crate::flats::WORLD;
use crate::measures;
use crate::scenes::WALL;

/// `surface.wgsl`'s words a flat column: HEAPS, then two words for each of SLICES heap slices (`live/look.rs`'s
/// SURF_WORDS).
pub const WORDS: usize = 28;
const HEAPS: usize = 10;
const SLICES: usize = 9;
/// A heap lower than this, front pixels, is no heap: the bed's own roughness.
const HEAP_MIN_PX: f32 = 2.0;
/// A particle slower than this is at rest, for a pile's slope.
const REST_M_S: f32 = 0.05;
/// A column's surface is the first particle from the top with two more within this many pixels under it, as the look
/// takes a surface (`surface.wgsl`'s RUN): a drop in the air is not one.
const RUN_PX: f32 = 3.0;
/// The look's sea and the particles' agree within this many rows: a surface row and the rounding of a level.
const MISS_PX: f32 = 3.0;
/// Columns either side judged with one for whether its surface is water (`look_sea_phantom`).
const DRY_RUN: usize = 2;
/// The particles' sea level in a column is the median over this many columns centred on it: a wave or a tilt counts,
/// a single column's jitter (a particle shouldered up out of the surface, a gap under spray) does not.
const LEVEL_WINDOW: usize = 9;

/// One sample of a flats run: what every measure reads.
pub struct Sample<'a> {
    pub flats: u32,
    /// A flat's columns, the view's width.
    pub cols: usize,
    /// World pixels from one flat's floor to the next.
    pub stride: i32,
    /// The view's bottom-left world pixel.
    pub origin: [i32; 2],
    pub pixel_m: f32,
    /// The flats' spacing in depth, metres: the dz grains and liquid cross (`Live::flat_spacing_m`).
    pub spacing_m: f32,
    /// Per particle: x, y, vx, vy in metres and m/s, and its material.
    pub parts: &'a [([f32; 4], u16)],
    /// Per flat and column, the look's words; empty with the 3D look off.
    pub surf: &'a [[u32; WORDS]],
    /// The look's slope per material id (`Look::slopes`): how a surface word names what stands there.
    pub slopes: &'a [f32],
    pub water: u16,
    /// Per particle its `State.w`, pore water in a grain (pixel-game-4#160); empty where not read.
    pub held: &'a [u32],
    pub vmax: f32,
    pub substeps: u32,
    /// Costs measured at this sample, by name: `view_ms`, `view_ms:<kernel>`, `cross_ms`, `sleep_ms`.
    pub costs: &'a [(String, f64)],
    /// Per particle, whether it is asleep (ADR 0050 stage B); empty unless a series asks.
    pub asleep: &'a [bool],
    /// Grid cells held solid by sleeping regions.
    pub rest_cells: u32,
    /// Per particle, its bean (ADR 0086), 0 for none; empty unless a series asks.
    pub beans: &'a [u32],
    /// The overhead band's top edge, metres (ADR 0078): matter over it is in flight, out of the grid.
    pub band_top_m: f32,
}

/// What a series measures: a material, a flat (the front where a measure needs one and none is given) and a region in
/// the flat's own pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    pub material: Option<u16>,
    pub flat: Option<u32>,
    pub region: Option<[i32; 4]>,
}

pub const NAMES: &[(&str, &str)] = &[
    ("matter", "front px"),
    ("particles", ""),
    ("pack_p99", ""),
    ("pack_max", ""),
    ("share", ""),
    ("depth_excess_m", "m"),
    ("hollow_px", "front px"),
    ("hollow_share", ""),
    ("mean_y_px", "px"),
    ("level_px", "px"),
    ("level_m", "m"),
    ("level_spread_px", "px"),
    ("look_level_px", "px"),
    ("look_level_spread_px", "px"),
    ("look_level_miss", ""),
    ("look_sea_phantom", ""),
    ("look_sea_phantom_x", "px"),
    ("look_sea_phantom_px", "px"),
    ("columns", ""),
    ("look_columns", ""),
    ("look_columns_share", ""),
    ("bed_columns", ""),
    ("look_over_rest_px", "px"),
    ("look_over_rest_cols", ""),
    ("look_under_rest_px", "px"),
    ("look_under_rest_cols", ""),
    ("look_air_px", "px"),
    ("look_air_cols", ""),
    ("look_bed_agree", ""),
    ("heap_depth", "flats"),
    ("heap_peak_px", "front px"),
    ("repose_deg", "deg"),
    ("repose_excess_deg", "deg"),
    ("vmax", "m/s"),
    ("substeps", ""),
    ("non_finite", ""),
    ("view_ms", "ms"),
    ("cross_ms", "ms"),
    ("asleep_share", ""),
    ("beans", ""),
    ("bean_gap_px", "px"),
    ("bean_torn_share", ""),
    ("speed_p50_px_s", "px/s"),
    ("speed_p90_px_s", "px/s"),
    ("speed_mean_px_s", "px/s"),
    ("rest_cells", ""),
    ("sleep_ms", "ms"),
];

/// The measures that need the particles' sleep read back.
pub const SLEEP: &[&str] = &["asleep_share", "rest_cells"];
pub const BEANS: &[&str] = &["beans", "bean_gap_px", "bean_torn_share"];

pub fn unit(name: &str) -> &'static str {
    if name.starts_with("view_ms:") {
        return "ms";
    }
    NAMES.iter().find(|n| n.0 == name).map_or("", |n| n.1)
}

/// A particle as (flat, x, y) in that flat's own pixels inside its walls; None outside every flat (taken by the
/// crossing, parked below the world).
fn local(s: &Sample, p: &[f32; 4]) -> Option<(u32, f32, f32)> {
    let (px, py) = (p[0] / s.pixel_m - s.origin[0] as f32, p[1] / s.pixel_m - s.origin[1] as f32);
    if !px.is_finite() || !py.is_finite() || py < 0.0 {
        return None;
    }
    let f = (py / s.stride as f32).floor() as u32;
    (f < s.flats).then(|| (f, px - WALL as f32, py - (f as i32 * s.stride) as f32 - WALL as f32))
}

fn inside(region: Option<[i32; 4]>, x: f32, y: f32) -> bool {
    region.is_none_or(|[x0, y0, x1, y1]| x >= x0 as f32 && x < x1 as f32 && y >= y0 as f32 && y < y1 as f32)
}

/// Front particles a particle of flat `f` stands for.
fn weight(f: u32) -> f64 {
    if f == 0 { 1.0 } else { f64::from(WORLD * WORLD) }
}

/// The filter's particles: flat, x, y, speed.
fn chosen<'a>(s: &'a Sample, fl: &'a Filter) -> impl Iterator<Item = (u32, f32, f32, f32)> + 'a {
    chosen_at(s, fl).map(|(_, c)| c)
}

/// As `chosen`, with each particle's index.
fn chosen_at<'a>(s: &'a Sample, fl: &'a Filter) -> impl Iterator<Item = (usize, (u32, f32, f32, f32))> + 'a {
    s.parts.iter().enumerate().filter_map(move |(k, (p, m))| {
        if fl.material.is_some_and(|w| w != *m) {
            return None;
        }
        let (f, x, y) = local(s, p)?;
        if fl.flat.is_some_and(|w| w != f) || (fl.flat.is_some() && !inside(fl.region, x, y)) {
            return None;
        }
        Some((k, (f, x, y, p[2].hypot(p[3]))))
    })
}

/// The filter's particles; for water and for all matter, with the pore water the grains hold, so a sea soaking in is
/// not lost.
fn matter(s: &Sample, fl: &Filter) -> f64 {
    let held = |k: usize| s.held.get(k).filter(|w| *w >> 24 == 1).map_or(0.0, |w| f64::from(w & 0x00ff_ffff) / f64::from(1u32 << 23));
    let pores = if fl.material.is_none_or(|m| m == s.water) { chosen_at(s, &Filter { material: None, ..*fl }).map(|(k, c)| held(k) * weight(c.0)).sum() } else { 0.0 };
    chosen(s, fl).map(|c| weight(c.0)).sum::<f64>() + pores
}

/// Median and the 10th to 90th percentile spread: a wave or a tilt shows, a dimple a few columns wide where a drop
/// lands does not.
fn median_spread(mut v: Vec<f32>) -> (f64, f64) {
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| f64::from(v[((v.len() - 1) as f32 * q).round() as usize]);
    (at(0.5), at(0.9) - at(0.1))
}

/// The flat's columns in the region: from its own pixels to the look's column index.
fn columns_of(s: &Sample, fl: &Filter) -> std::ops::Range<i32> {
    let w = s.cols as i32 - 2 * WALL;
    match fl.region {
        Some([x0, _, x1, _]) => x0.max(0)..x1.min(w),
        None => 0..w,
    }
}

/// Per column of the flat in the region, the sea's top in rows above its inner floor where the column's surface (its
/// first run of matter from the top) is the liquid's, None where it is something else or nothing.
fn sea(s: &Sample, fl: &Filter) -> Vec<Option<f32>> {
    tops(s, fl).into_iter().map(|t| t.and_then(|(y, wet)| wet.then_some(y))).collect()
}

/// Per column of the flat in the region, its surface in rows above its inner floor and whether that is the liquid's
/// (the filter's material, water by default); None for a column with no run of matter.
fn tops(s: &Sample, fl: &Filter) -> Vec<Option<(f32, bool)>> {
    let liquid = fl.material.unwrap_or(s.water);
    let cols = columns_of(s, fl);
    let mut ys: Vec<Vec<(f32, bool)>> = vec![Vec::new(); cols.len()];
    let flat = fl.flat.unwrap_or(0);
    for (p, m) in s.parts {
        let Some((f, x, y)) = local(s, p) else { continue };
        let c = x.floor() as i32;
        if f == flat && cols.contains(&c) && inside(fl.region, x, y) {
            ys[(c - cols.start) as usize].push((y, *m == liquid));
        }
    }
    ys.into_iter()
        .map(|mut v| {
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let top = v.windows(3).find(|w| w[0].0 - w[2].0 <= RUN_PX)?;
            Some((top[0].0.floor() + 1.0, top[0].1))
        })
        .collect()
}

/// The share of the flat's columns with a look sea (word 2) and matter, where the surface is not the liquid (nor in
/// the columns round it) and that sea stands more than MISS_PX over it: the look's water where no water is. Columns without particles are left out:
/// static rock and the box's terrain are not particles, their words carry the sea across them, and the look draws
/// them over it. With it, where: the median phantom column (its own pixels from the left wall) and the most a sea
/// stands over dry matter, in rows.
fn look_sea_phantom(s: &Sample, fl: &Filter) -> (f64, f64, f64) {
    if s.surf.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let look = words(s, fl).map(|w| word_f(w[2]));
    let t = tops(s, fl);
    // Dry where at most one of the five columns round it is water: a film a few rows deep is sparse, and one column's
    // top run can be the bed's grains under it.
    let wet = |i: usize| t[i.saturating_sub(DRY_RUN)..(i + DRY_RUN + 1).min(t.len())].iter().filter(|c| c.is_some_and(|c| c.1)).count() > 1;
    let (mut seas, mut at, mut over) = (0u32, Vec::new(), 0f32);
    for (i, (l, c)) in look.zip(columns_of(s, fl)).enumerate() {
        let Some((ground, _)) = t.get(i).copied().flatten() else { continue };
        if l < 0.0 {
            continue;
        }
        seas += 1;
        let up = l - WALL as f32 - ground;
        if !wet(i) && up > MISS_PX {
            at.push(c);
            over = over.max(up);
        }
    }
    if seas == 0 {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let x = at.get(at.len() / 2).map_or(-1.0, |&c| f64::from(c));
    (at.len() as f64 / f64::from(seas), x, f64::from(over))
}

fn levels(s: &Sample, fl: &Filter) -> Vec<f32> {
    smooth(&sea(s, fl)).into_iter().flatten().collect()
}

/// Each wet column's level as the median of the wet columns within LEVEL_WINDOW centred on it.
fn smooth(sea: &[Option<f32>]) -> Vec<Option<f32>> {
    let h = LEVEL_WINDOW / 2;
    (0..sea.len())
        .map(|i| {
            sea[i]?;
            let mut w: Vec<f32> = sea[i.saturating_sub(h)..(i + h + 1).min(sea.len())].iter().flatten().copied().collect();
            w.sort_by(f32::total_cmp);
            Some(w[w.len() / 2])
        })
        .collect()
}

/// The share of the flat's sea columns where the look puts the sea more than MISS_PX from the particles' or not at all:
/// the look's water not standing where the water is.
fn look_level_miss(s: &Sample, fl: &Filter) -> f64 {
    if s.surf.is_empty() {
        return f64::NAN;
    }
    let look = words(s, fl).map(|w| word_f(w[2]));
    let (mut wet, mut miss) = (0u32, 0u32);
    for (p, l) in smooth(&sea(s, fl)).into_iter().zip(look) {
        if let Some(p) = p {
            wet += 1;
            miss += u32::from(l < 0.0 || (l - WALL as f32 - p).abs() > MISS_PX);
        }
    }
    if wet == 0 { f64::NAN } else { f64::from(miss) / f64::from(wet) }
}

fn word_f(w: u32) -> f32 {
    f32::from_bits(w)
}

/// The look's words for the filter's flat, by column in the region.
fn words<'a>(s: &'a Sample, fl: &Filter) -> impl Iterator<Item = &'a [u32; WORDS]> + 'a {
    let f = fl.flat.unwrap_or(0) as usize;
    let base = f * s.cols + WALL as usize;
    columns_of(s, fl).filter_map(move |c| s.surf.get(base + c as usize))
}

/// The look's sea level per column of the flat, rows above its inner floor (word 2; dry columns left out).
fn look_levels(s: &Sample, fl: &Filter) -> Vec<f32> {
    words(s, fl).map(|w| word_f(w[2])).filter(|l| *l >= 0.0).map(|l| l - WALL as f32).collect()
}

/// Columns of the flat holding at least two of the material's particles.
fn columns(s: &Sample, fl: &Filter) -> f64 {
    let fl = Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl };
    let cols = columns_of(s, &fl);
    let mut n = vec![0u32; cols.len()];
    for (_, x, _, _) in chosen(s, &fl) {
        let c = x.floor() as i32;
        if cols.contains(&c) {
            n[(c - cols.start) as usize] += 1;
        }
    }
    n.iter().filter(|&&k| k >= 2).count() as f64
}

/// Columns of the flat whose bed, the first run of particles from the top that is not the water, is the material's;
/// with it the agreement of those with the columns the look takes for the material's (`look_columns`): the columns in
/// both over the columns in either. Lava that sinks under its sea is the bed there and the look rightly draws it;
/// lava under soil is not.
fn bed_columns(s: &Sample, fl: &Filter) -> Result<(f64, f64), String> {
    let m = fl.material.ok_or("bed_columns needs a material")?;
    let slope = *s.slopes.get(usize::from(m)).ok_or("no slope for the material")?;
    let fl = Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl };
    let (mut bed, mut both, mut either) = (0usize, 0usize, 0usize);
    for (b, w) in bed_materials(s, &fl).into_iter().zip(words(s, &fl)) {
        let in_bed = b == Some(m);
        let in_look = w[0] != 0 && (word_f(w[9]) - slope).abs() < 1e-4;
        bed += usize::from(in_bed);
        both += usize::from(in_bed && in_look);
        either += usize::from(in_bed || in_look);
    }
    Ok((bed as f64, if either > 0 { both as f64 / either as f64 } else { f64::NAN }))
}

/// Columns of the flat whose surface the look takes for the material's: a surface whose bed stands at its slope.
fn look_columns(s: &Sample, fl: &Filter) -> Result<f64, String> {
    let m = fl.material.ok_or("look_columns needs a material")?;
    let slope = *s.slopes.get(usize::from(m)).ok_or("no slope for the material")?;
    Ok(words(s, fl).filter(|w| w[0] != 0 && (word_f(w[9]) - slope).abs() < 1e-4).count() as f64)
}

/// The landscape's highest heap across the depth as `ground.wgsl` mixes it, every SLICES - 1 steps of a flat, in
/// front pixels: (depth in flats, height). Columns over the region in each flat's own.
fn heap_peak(s: &Sample, fl: &Filter) -> (f64, f64) {
    if s.surf.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let k = s.flats as usize;
    let all = Filter { flat: None, ..*fl };
    let h: Vec<Vec<f32>> = (0..k)
        .map(|f| {
            let scale = if f == 0 { 1.0 } else { WORLD as f32 };
            let ff = Filter { flat: Some(f as u32), ..all };
            (0..SLICES).map(|sl| words(s, &ff).map(|w| word_f(w[HEAPS + 2 * sl])).fold(0.0f32, f32::max) * scale).collect()
        })
        .collect();
    let steps = SLICES - 1;
    let (mut best, mut at) = (0.0f32, f64::NAN);
    for i in 0..=(k - 1) * steps {
        let (f, u) = (i / steps, i % steps);
        let v = if f + 1 >= k { h[k - 1][0] } else { h[f][u].max(h[f + 1][steps - u]) };
        if v > best {
            (best, at) = (v, i as f64 / steps as f64);
        }
    }
    if best < HEAP_MIN_PX { (f64::NAN, f64::from(best)) } else { (at, f64::from(best)) }
}

/// The pile's flanks, degrees, averaged: the material's resting top per column of the flat.
fn repose(s: &Sample, fl: &Filter) -> f64 {
    let fl = Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl };
    let cols = columns_of(s, &fl);
    let (mut px, mut py, mut v) = (vec![], vec![], vec![]);
    for (_, x, y, sp) in chosen(s, &fl) {
        px.push(x);
        py.push(y);
        v.push(sp);
    }
    let profile = measures::surface_profile(&px, &py, &v, cols.start, cols.end, 0.0, REST_M_S);
    measures::flank_angles(&profile).map_or(f64::NAN, |(l, r)| f64::from(0.5 * (l + r)))
}

/// The most a pile of the filter's material stands over the flat beside it in depth past repose, metres: the
/// difference less the flats' spacing times tan phi (ADR 0050 stage C, grains), at most about a pixel of the coarser
/// flat once the grains have crossed. Each flat's resting top per column above its inner floor in metres, a column with
/// none standing at its floor; a column of a flat behind faces the `WORLD` (or one) columns in front of it about the
/// frame's middle, as the crossing pairs them.
fn depth_excess(s: &Sample, fl: &Filter) -> Result<f64, String> {
    let m = fl.material.ok_or("depth_excess_m needs a material")?;
    let tan = s.slopes.get(usize::from(m)).copied().filter(|t| *t > 0.0).ok_or("depth_excess_m needs a grain")?;
    let cols = columns_of(s, &Filter::default());
    let tops: Vec<Vec<f32>> = (0..s.flats)
        .map(|f| {
            let (mut px, mut py, mut v) = (vec![], vec![], vec![]);
            for (_, x, y, sp) in chosen(s, &Filter { material: Some(m), flat: Some(f), region: None }) {
                px.push(x);
                py.push(y);
                v.push(sp);
            }
            let scale = if f == 0 { 1.0 } else { WORLD as f32 };
            measures::surface_profile(&px, &py, &v, cols.start, cols.end, 0.0, REST_M_S).into_iter().map(|h| h * s.pixel_m * scale).collect()
        })
        .collect();
    let at = |x: i32| (x - WALL).clamp(cols.start, cols.end - 1) as usize;
    let mut worst = f64::NEG_INFINITY;
    for f in 0..tops.len().saturating_sub(1) {
        let ka = if f == 0 { WORLD } else { 1 };
        for u in cols.clone() {
            let x0 = ka * (u + WALL) - (ka - 1) * (s.cols as i32 / 2);
            if x0 - WALL < cols.start || x0 + ka - WALL > cols.end {
                continue;
            }
            let ha = (0..ka).map(|k| tops[f][at(x0 + k)]).sum::<f32>() / ka as f32;
            let hb = tops[f + 1][u as usize];
            worst = worst.max(f64::from((ha - hb).abs() - s.spacing_m * tan));
        }
    }
    Ok(worst)
}

/// The beans (ADR 0086) of the chosen particles: how many, the widest gap between a bean's two pixels, px (1 at
/// rest), and the share torn: a gap past 1.5 px or a pixel without its partner.
fn beans(s: &Sample, fl: &Filter) -> (f64, f64, f64) {
    let mut by: std::collections::BTreeMap<u32, Vec<[f32; 2]>> = std::collections::BTreeMap::new();
    for (k, (p, m)) in s.parts.iter().enumerate() {
        let b = s.beans.get(k).copied().unwrap_or(0);
        if b != 0 && fl.material.is_none_or(|f| f == *m) {
            by.entry(b).or_default().push([p[0], p[1]]);
        }
    }
    let gaps: Vec<Option<f32>> = by.values().map(|q| (q.len() == 2).then(|| (q[0][0] - q[1][0]).hypot(q[0][1] - q[1][1]) / s.pixel_m)).collect();
    let n = gaps.len() as f64;
    let widest = gaps.iter().flatten().fold(0.0f32, |a, &g| a.max(g));
    let torn = gaps.iter().filter(|g| g.is_none_or(|g| g > 1.5)).count() as f64;
    (n, f64::from(widest), if n > 0.0 { torn / n } else { 0.0 })
}

/// One measure of one sample.
pub fn take(name: &str, s: &Sample, fl: &Filter) -> Result<f64, String> {
    Ok(match name {
        "matter" => matter(s, fl),
        "particles" => chosen(s, fl).count() as f64,
        "pack_p99" => columns::pack(s, fl, 0.99),
        "pack_max" => columns::pack(s, fl, 1.0),
        // The mean height of the filter's particles over their flat's inner floor, its own pixels: matter sinking into
        // what it stands on shows here whatever the look draws.
        "mean_y_px" => {
            let (n, sum) = chosen(s, fl).fold((0usize, 0.0f64), |(n, sum), c| (n + 1, sum + f64::from(c.2)));
            if n > 0 { sum / n as f64 } else { f64::NAN }
        }
        "share" => {
            let all = matter(s, &Filter { flat: None, region: None, ..*fl });
            let here = matter(s, &Filter { flat: Some(fl.flat.unwrap_or(0)), ..*fl });
            if all > 0.0 { here / all } else { f64::NAN }
        }
        "level_px" => median_spread(levels(s, fl)).0,
        // In metres of the world, a flat behind's pixel being WORLD of the front's: levels compare across flats.
        "level_m" => {
            let scale = if fl.flat.unwrap_or(0) == 0 { 1.0 } else { f64::from(WORLD) };
            median_spread(levels(s, fl)).0 * f64::from(s.pixel_m) * scale
        }
        "level_spread_px" => median_spread(levels(s, fl)).1,
        "look_level_px" => median_spread(look_levels(s, fl)).0,
        "look_level_miss" => look_level_miss(s, fl),
        "look_sea_phantom" => look_sea_phantom(s, fl).0,
        "look_sea_phantom_x" => look_sea_phantom(s, fl).1,
        "look_sea_phantom_px" => look_sea_phantom(s, fl).2,
        "look_level_spread_px" => median_spread(look_levels(s, fl)).1,
        "columns" => columns(s, fl),
        "look_columns" => look_columns(s, fl)?,
        "bed_columns" => bed_columns(s, fl)?.0,
        "look_over_rest_px" => look_rest(s, fl)[0],
        "look_over_rest_cols" => look_rest(s, fl)[1],
        "look_under_rest_px" => look_rest(s, fl)[2],
        "look_under_rest_cols" => look_rest(s, fl)[3],
        "look_air_px" => look_air(s, fl)[0],
        "look_air_cols" => look_air(s, fl)[1],
        "look_bed_agree" => bed_columns(s, fl)?.1,
        "look_columns_share" => {
            let n = columns(s, fl);
            if n > 0.0 { look_columns(s, fl)? / n } else { f64::NAN }
        }
        "heap_depth" => heap_peak(s, fl).0,
        "heap_peak_px" => heap_peak(s, fl).1,
        "repose_deg" => repose(s, fl),
        "depth_excess_m" => depth_excess(s, fl)?,
        "hollow_px" => columns::hollow(s, fl).0,
        "hollow_share" => {
            let (air, under) = columns::hollow(s, fl);
            if under > 0.0 { air / under } else { f64::NAN }
        }
        "repose_excess_deg" => {
            let m = fl.material.ok_or("repose_excess_deg needs a material")?;
            let slope = s.slopes.get(usize::from(m)).copied().unwrap_or(f32::NAN);
            repose(s, fl) - f64::from(slope.atan().to_degrees())
        }
        "asleep_share" => {
            let (n, asleep) = chosen_at(s, fl).fold((0usize, 0usize), |(n, a), (k, _)| (n + 1, a + usize::from(s.asleep.get(k).copied().unwrap_or(false))));
            if n > 0 { asleep as f64 / n as f64 } else { f64::NAN }
        }
        "rest_cells" => f64::from(s.rest_cells),
        "beans" => beans(s, fl).0,
        "bean_gap_px" => beans(s, fl).1,
        "bean_torn_share" => beans(s, fl).2,
        // The filter's particles' speeds in grid pixels a second, the units the sleep's thresholds are in.
        n @ ("speed_p50_px_s" | "speed_p90_px_s") => {
            let mut v: Vec<f64> = chosen(s, fl).map(|c| f64::from(c.3 / s.pixel_m)).filter(|v| v.is_finite()).collect();
            v.sort_by(f64::total_cmp);
            let q = if n == "speed_p50_px_s" { 0.5 } else { 0.9 };
            v.get(((v.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(f64::NAN)
        }
        // A region's mean velocity, the measure for a heap at rest (docs/learnings/settle.md: per-particle stillness
        // never passes on the GPU).
        "speed_mean_px_s" => {
            let v: Vec<f64> = chosen(s, fl).map(|c| f64::from(c.3 / s.pixel_m)).filter(|v| v.is_finite()).collect();
            if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 }
        }
        "vmax" => f64::from(s.vmax),
        "substeps" => f64::from(s.substeps),
        "non_finite" => s.parts.iter().filter(|(p, _)| p.iter().any(|v| !v.is_finite())).count() as f64,
        n if n == "cross_ms" || n == "sleep_ms" || n == "view_ms" || n.starts_with("view_ms:") => s.costs.iter().find(|c| c.0 == n).map_or(f64::NAN, |c| c.1),
        other => return Err(format!("no flats measure {other}")),
    })
}

/// A frame of the 3D look as the case captured it, rows from the top, with the look's provenance beside each pixel
/// where it was read back: what was drawn there, its depth and the flat and column its colour came from (ADR 0059
/// decision 2). Image measures are defined on the provenance, not guessed from colours.
pub struct Frame<'a> {
    pub w: u32,
    pub h: u32,
    pub rgba: &'a [u8],
    pub prov: Option<&'a [u32]>,
}

/// The image measures (`crate::flatlook`, ADR 0059 decision 3) as series: `look:<measure>/<value>`, for instance
/// `look:edges/wall px` or `look:cracks/share`, over the frame and its provenance. A case with one reads the
/// provenance back each sample.
pub const LOOK: &str = "look:";

/// An image measure of `frame`; None when `name` is not one.
pub fn image(name: &str, frame: &Frame) -> Option<Result<f64, String>> {
    let (measure, value) = name.strip_prefix(LOOK)?.split_once('/')?;
    Some(look(measure, value, frame))
}

#[cfg(feature = "gpu-view")]
fn look(measure: &str, value: &str, frame: &Frame) -> Result<f64, String> {
    use crate::flatlook;
    let prov = frame.prov.ok_or("an image measure needs the look's provenance")?;
    let f = flatlook::Frame::new(frame.w as usize, frame.h as usize, frame.rgba, prov)?;
    let all = flatlook::all(&f);
    let m = all.iter().find(|m| m.name == measure).ok_or(format!("no look measure {measure}"))?;
    m.get(value).ok_or(format!("look measure {measure} has no {value}"))
}

#[cfg(not(feature = "gpu-view"))]
fn look(_: &str, _: &str, _: &Frame) -> Result<f64, String> {
    Err("image measures need the gpu-view feature".into())
}

/// The frame dimmed with the pixels blamed by the image measures among `names` painted over it, each in its colour
/// (`flatlook::colour`): what a look case's WRONG points at.
#[cfg(feature = "gpu-view")]
pub fn blame(names: &[&str], frame: &Frame) -> Result<Vec<u8>, String> {
    use crate::flatlook;
    let prov = frame.prov.ok_or("an image measure needs the look's provenance")?;
    let f = flatlook::Frame::new(frame.w as usize, frame.h as usize, frame.rgba, prov)?;
    let wanted: Vec<&str> = names.iter().filter_map(|n| n.strip_prefix(LOOK)?.split_once('/').map(|(m, _)| m)).collect();
    let all: Vec<_> = flatlook::all(&f).into_iter().filter(|m| wanted.contains(&m.name)).collect();
    Ok(flatlook::overlay(&f, frame.rgba, &all))
}

#[cfg(not(feature = "gpu-view"))]
pub fn blame(_: &[&str], _: &Frame) -> Result<Vec<u8>, String> {
    Err("image measures need the gpu-view feature".into())
}

/// An image measure's unit: pixels where the value counts them.
pub fn image_unit(name: &str) -> Option<&'static str> {
    let (_, value) = name.strip_prefix(LOOK)?.split_once('/')?;
    Some(if value.contains("px") || value == "longest" || value == "max" { "px" } else { "" })
}

#[cfg(test)]
#[path = "flats_measure_tests.rs"]
mod tests;

#[path = "flats_columns.rs"]
mod columns;
pub use columns::columns_csv;
use columns::{bed_materials, look_air, look_rest};
