//! The water's measures: what shows under the front's waterline, where the meniscus sits on it, how far a crest
//! reaches in depth, and seas or ground standing as slabs.

use super::{Frame, Measure, LOOK_PX};
use jp_gpu::Kind;

/// The front's water line, where a column has no meniscus, is the top of a run of its liquid at least 2 look pixels
/// deep: one stray row of front water (a drop's trail) is not a surface.
const WATER_MIN: usize = 2 * LOOK_PX;
/// The meniscus's lit row sits one look pixel over the water's top row (`relief.wgsl`'s `finish`): that offset is
/// the design, anything else a misalignment.
const MENISCUS_AT: i64 = LOOK_PX as i64;
/// The front water's top is looked for this far either side of the meniscus: 10 look pixels, further than any wave
/// moves the line in one column.
const MENISCUS_WIN: usize = 10 * LOOK_PX;
/// A crest is sea standing over its flat's median sea top by more than 6 look pixels: at rest a flat's sea top varies
/// by 1 or 2 across the frame (the dither between flats, a slope of shore).
const CREST_ROWS: usize = 6 * LOOK_PX;
/// A crest drawn through a flat or more of depth in one column is a fin, not a wave on one flat: a raised flat's
/// surface ramps to its neighbours over half a flat either side.
const FIN_DEPTH: f32 = 1.0;
/// A slab is a face standing at least 15 look pixels tall down one column...
const SLAB_SIDE: usize = 15 * LOOK_PX;
/// ...while its depth changes by under 0.4 of a flat. A level sea in the viewer's perspective climbs a flat in about
/// 10 look pixels (30 rows, measured at rest), so 15 look pixels of it span 1.5 flats; under 0.4 is a surface four
/// times steeper than level or more: a sheet with a vertical side, not a slope.
const SLAB_DEPTH: f32 = 0.4;
/// A face counts as a slab once it is 3 look pixels wide: a single column of steep sea is a crest's edge.
const SLAB_W: usize = 3 * LOOK_PX;

/// The front's water line in each column: the first run of front water and meniscus rows with no sky and no sea at
/// depth straight under it, at its meniscus row if it has one, else at its top if it is at least WATER_MIN deep.
fn waterline(f: &Frame, x: usize) -> Option<usize> {
    let w = f.w;
    let mut y = 0;
    while y < f.h {
        let top = y;
        let mut meniscus = None;
        while y < f.h && matches!(f.prov[y * w + x].kind, Kind::FrontWater | Kind::Meniscus) {
            if meniscus.is_none() && f.prov[y * w + x].kind == Kind::Meniscus {
                meniscus = Some(y);
            }
            y += 1;
        }
        // Anything the march drew at depth straight under the run, sky, a sea, ground, a heap or a card: the cut face
        // is air there, so the run is matter in the air (a drop in front of the horizon, a wave's lip, the roof of a
        // pocket in a breaking wave), not a surface, as `surface.wgsl`'s `hung` takes it. Under its own water the
        // front is drawn down to its bed, through or as the seabed, and never has any of these under it. Drops hanging
        // from the lip are passed over.
        let mut z = y;
        while z < f.h && f.prov[z * w + x].kind == Kind::Spray {
            z += 1;
        }
        let in_flight = z < f.h && matches!(f.prov[z * w + x].kind, Kind::Sky | Kind::Sea | Kind::Ground | Kind::Heap | Kind::Card);
        if !in_flight {
            if meniscus.is_some() {
                return meniscus;
            }
            if y - top >= WATER_MIN {
                return Some(top);
            }
        }
        y += 1;
    }
    None
}

/// Opaque under the water: under the front's water line, a pixel of a kind that cannot be seen through the front's
/// liquid (a surface at depth, a heap, a card, sky, background, nothing). Pixels, columns, the worst column and the
/// share of what lies under the line.
pub fn under_water(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    let (mut under, mut cols, mut worst) = (0usize, 0usize, (0usize, -1.0));
    for x in (0..w).filter(|&x| f.inside[x]) {
        let Some(top) = waterline(f, x) else { continue };
        let mut n = 0;
        for y in top..h {
            under += 1;
            let k = f.prov[y * w + x].kind;
            if matches!(k, Kind::Sea | Kind::Ground | Kind::Heap | Kind::Card | Kind::Sky | Kind::Background | Kind::None | Kind::Other) {
                mask[y * w + x] = true;
                n += 1;
            }
        }
        cols += usize::from(n > 0);
        if n > worst.0 {
            worst = (n, x as f64);
        }
    }
    let px = mask.iter().filter(|b| **b).count();
    let values = vec![("px", px as f64), ("cols", cols as f64), ("worst x", worst.1), ("share", px as f64 / under.max(1) as f64)];
    Measure { name: "under water", values, mask: Some(mask) }
}

/// A line of glass down the front's liquid as drawn: in a row, a run of the front's water seen through (through or the
/// seabed) at most `GLASS_W` wide with the front's water drawn as it is on both sides. A block of water landing
/// column by column drew one where a column alone had touched down (bug 30). Pixels, columns.
pub fn glass_lines(f: &Frame) -> Measure {
    const GLASS_W: usize = 2 * LOOK_PX;
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    let seen = |k: Kind| matches!(k, Kind::Through | Kind::Seabed);
    for y in 0..h {
        let mut x = 1;
        while x + 1 < w {
            if !seen(f.prov[y * w + x].kind) || f.prov[y * w + x - 1].kind != Kind::FrontWater {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < w && seen(f.prov[y * w + x].kind) {
                x += 1;
            }
            if x < w && x - x0 <= GLASS_W && f.prov[y * w + x].kind == Kind::FrontWater {
                (x0..x).for_each(|i| mask[y * w + i] = true);
            }
        }
    }
    let px = mask.iter().filter(|b| **b).count();
    let cols = (0..w).filter(|&x| (0..h).any(|y| mask[y * w + x])).count();
    Measure { name: "glass lines", values: vec![("px", px as f64), ("cols", cols as f64)], mask: Some(mask) }
}

/// The meniscus against the water's top: per column with a meniscus, the top front water row less the top meniscus
/// row less MENISCUS_AT, and the rows of the front's liquid standing over the meniscus. Columns, the largest and mean
/// offset in frame rows, columns off, columns with no front water near, the most rows over.
pub fn meniscus(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    let (mut cols, mut off, mut lost, mut sum, mut max, mut over) = (0, 0, 0, 0i64, 0i64, 0usize);
    for x in (0..w).filter(|&x| f.inside[x]) {
        let Some(m) = (0..h).find(|&y| f.prov[y * w + x].kind == Kind::Meniscus) else { continue };
        cols += 1;
        let mut above = 0;
        while above < m && matches!(f.prov[(m - above - 1) * w + x].kind, Kind::FrontWater | Kind::Through) {
            above += 1;
        }
        over = over.max(above);
        (m - above..m).for_each(|y| mask[y * w + x] = true);
        let win = m.saturating_sub(MENISCUS_WIN)..(m + MENISCUS_WIN).min(h);
        let Some(top) = win.clone().find(|&y| f.prov[y * w + x].kind == Kind::FrontWater) else {
            lost += 1;
            continue;
        };
        let d = top as i64 - m as i64 - MENISCUS_AT;
        sum += d.abs();
        max = max.max(d.abs());
        if d != 0 {
            off += 1;
            (top.min(m)..=top.max(m)).for_each(|y| mask[y * w + x] = true);
        }
    }
    let found = (cols - lost).max(1);
    let values = vec![
        ("cols", cols as f64),
        ("max", max as f64),
        ("mean", sum as f64 / found as f64),
        ("cols off", off as f64),
        ("no water", lost as f64),
        ("max over", over as f64),
    ];
    Measure { name: "meniscus", values, mask: Some(mask) }
}

/// Crest reach: sea pixels standing more than CREST_ROWS over their flat's median sea top (the median over columns of
/// the top row of that flat's sea), and in each column the depth those pixels span. Pixels, columns, the most rows over,
/// the largest and mean span in flats, and columns spanning FIN_DEPTH or more (fins).
pub fn crests(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut tops: Vec<Vec<usize>> = vec![Vec::new(); 8];
    for x in (0..w).filter(|&x| f.inside[x]) {
        let mut seen = [false; 8];
        for y in 0..h {
            let p = f.prov[y * w + x];
            if p.kind == Kind::Sea && !seen[p.flat as usize & 7] {
                seen[p.flat as usize & 7] = true;
                tops[p.flat as usize & 7].push(y);
            }
        }
    }
    let median: Vec<Option<usize>> = tops
        .iter_mut()
        .map(|t| {
            t.sort_unstable();
            t.get(t.len() / 2).copied()
        })
        .collect();
    let mut mask = vec![false; w * h];
    let (mut px, mut cols, mut rise, mut fins, mut span_max, mut span_sum) = (0, 0, 0, 0, 0f32, 0f32);
    for x in (0..w).filter(|&x| f.inside[x]) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for y in 0..h {
            let p = f.prov[y * w + x];
            let Some(m) = median[p.flat as usize & 7] else { continue };
            if p.kind != Kind::Sea || y + CREST_ROWS >= m {
                continue;
            }
            mask[y * w + x] = true;
            px += 1;
            rise = rise.max(m - y);
            if let Some(d) = p.depth {
                (lo, hi) = (lo.min(d), hi.max(d));
            }
        }
        if hi >= lo {
            cols += 1;
            span_max = span_max.max(hi - lo);
            span_sum += hi - lo;
            fins += usize::from(hi - lo >= FIN_DEPTH);
        }
    }
    let values = vec![
        ("px", px as f64),
        ("cols", cols as f64),
        ("rise", rise as f64),
        ("span", f64::from(span_max)),
        ("mean span", f64::from(span_sum / cols.max(1) as f32)),
        ("fin cols", fins as f64),
    ];
    Measure { name: "crests", values, mask: Some(mask) }
}

/// Slabs: sea or ground drawn as a face SLAB_SIDE tall or more down a column within SLAB_DEPTH of depth (a sheet with
/// a vertical side, where a surface in perspective climbs a flat in a few look pixels). Faces at least SLAB_W wide,
/// their pixels (and of those, ground's), the tallest run, the widest face, the worst one's column.
pub fn slabs(f: &Frame) -> Measure {
    let (w, h) = (f.w, f.h);
    let mut mask = vec![false; w * h];
    let mut tallest = (0, -1.0);
    for x in (0..w).filter(|&x| f.inside[x]) {
        let mut y = 0;
        while y < h {
            let p = f.prov[y * w + x];
            if !matches!(p.kind, Kind::Sea | Kind::Ground) || p.depth.is_none() {
                y += 1;
                continue;
            }
            // A run of one kind with a depth, then every window of SLAB_SIDE rows in it within SLAB_DEPTH.
            let y0 = y;
            while y < h && f.prov[y * w + x].kind == p.kind && f.prov[y * w + x].depth.is_some() {
                y += 1;
            }
            let d = |r: usize| f.prov[r * w + x].depth.unwrap_or(0.0);
            let mut top = y0;
            while top + SLAB_SIDE <= y {
                let mut end = top + SLAB_SIDE;
                if (d(top) - d(end - 1)).abs() >= SLAB_DEPTH {
                    top += 1;
                    continue;
                }
                while end < y && (d(top) - d(end)).abs() < SLAB_DEPTH {
                    end += 1;
                }
                (top..end).for_each(|r| mask[r * w + x] = true);
                if end - top > tallest.0 {
                    tallest = (end - top, x as f64);
                }
                top = end;
            }
        }
    }
    let (blob, at) = super::label(&mask, w);
    let wide = |i: usize| blob.get(i).is_some_and(|b| b.wide() >= SLAB_W);
    mask.iter_mut().zip(&at).for_each(|(m, &i)| *m = *m && wide(i));
    let faces: Vec<_> = blob.iter().filter(|b| b.wide() >= SLAB_W).collect();
    let px = mask.iter().filter(|b| **b).count();
    let ground = mask.iter().zip(&f.prov).filter(|(m, p)| **m && p.kind == Kind::Ground).count();
    let values = vec![
        ("count", faces.len() as f64),
        ("px", px as f64),
        ("ground px", ground as f64),
        ("side", faces.iter().map(|b| b.tall()).max().unwrap_or(0) as f64),
        ("wide", faces.iter().map(|b| b.wide()).max().unwrap_or(0) as f64),
        ("worst x", if faces.is_empty() { -1.0 } else { tallest.1 }),
    ];
    Measure { name: "slabs", values, mask: Some(mask) }
}

#[cfg(test)]
mod tests {
    use super::super::synth;
    use super::*;

    type Px = (Kind, f32, u32, u32, Option<f32>);
    const SKY: Px = (Kind::Sky, 20.0, 0, 0, None);

    /// The front's water at the glass from row 30: the meniscus's lit row, the water's top row, the dark band, then
    /// the bed seen through; sea at depth over it from row `sea`.
    fn front(y: usize, sea: usize) -> Px {
        match y {
            30..=32 => (Kind::Meniscus, 200.0, 0, 0, None),
            33..=35 => (Kind::FrontWater, 150.0, 0, 0, None),
            36..=47 => (Kind::Meniscus, 60.0, 0, 0, None),
            48.. => (Kind::Seabed, 90.0, 0, 0, Some(1.0)),
            _ if y >= sea => (Kind::Sea, 80.0, 1, 0, Some(1.0)),
            _ => SKY,
        }
    }

    #[test]
    fn a_surface_under_the_waterline_is_opaque_under_water() {
        let clean = synth(30, 90, |_, y| front(y, 20));
        let m = under_water(&clean);
        assert_eq!(m.get("px"), Some(0.0));
        let f = synth(30, 90, |x, y| if (10..20).contains(&x) && (60..70).contains(&y) { (Kind::Heap, 90.0, 1, 0, Some(1.0)) } else { front(y, 20) });
        let m = under_water(&f);
        assert_eq!((m.get("px"), m.get("cols")), (Some(100.0), Some(10.0)));
    }

    #[test]
    fn a_drop_falling_in_the_sky_is_not_a_waterline() {
        // Front water rows 30 to 49 over the island's front matter, and a drop 9 rows tall in the sky over it.
        let col = |y: usize| match y {
            5..=13 => (Kind::FrontWater, 150.0, 0, 0, None),
            30..=49 => (Kind::FrontWater, 150.0, 0, 0, None),
            50.. => (Kind::Front, 90.0, 0, 0, None),
            _ => SKY,
        };
        assert_eq!(under_water(&synth(30, 90, |_, y| col(y))).get("px"), Some(0.0));
        // A hole under the water is drawn as background, not sky: still opaque under water.
        let holed = synth(30, 90, |x, y| if x < 5 && (40..50).contains(&y) { (Kind::Background, 20.0, 0, 0, None) } else { col(y) });
        assert_eq!(under_water(&holed).get("px"), Some(50.0));
    }

    #[test]
    fn a_column_of_glass_in_the_front_water_is_a_line() {
        let fw = (Kind::FrontWater, 150.0, 0, 0, None);
        let f = synth(30, 20, |x, _| if (10..12).contains(&x) { (Kind::Through, 40.0, 0, 0, None) } else { fw });
        assert_eq!((glass_lines(&f).get("px"), glass_lines(&f).get("cols")), (Some(40.0), Some(2.0)));
        // Glass wider than two look pixels is the water seen through, not a line.
        let wide = synth(30, 20, |x, _| if (5..20).contains(&x) { (Kind::Seabed, 40.0, 0, 0, None) } else { fw });
        assert_eq!(glass_lines(&wide).get("px"), Some(0.0));
    }

    #[test]
    fn a_lip_over_air_in_the_cut_face_is_not_a_waterline() {
        // A wave's lip, front water rows 30 to 39, with a heap at depth under it where the cut face is air (bug 30's
        // leftover in flats/lava-stream-look), then the front's own water from row 60.
        let col = |y: usize| match y {
            30..=37 => (Kind::FrontWater, 150.0, 0, 0, None),
            38..=39 => (Kind::Spray, 150.0, 0, 0, None),
            40..=59 => (Kind::Heap, 90.0, 0, 0, Some(0.3)),
            60..=69 => (Kind::FrontWater, 150.0, 0, 0, None),
            70.. => (Kind::Seabed, 90.0, 0, 0, Some(1.0)),
            _ => SKY,
        };
        assert_eq!(under_water(&synth(30, 90, |_, y| col(y))).get("px"), Some(0.0));
    }

    #[test]
    fn the_meniscus_one_row_over_the_water_is_aligned() {
        let f = synth(30, 90, |_, y| front(y, 20));
        let m = meniscus(&f);
        assert_eq!((m.get("cols"), m.get("max"), m.get("max over")), (Some(30.0), Some(0.0), Some(0.0)));
        // Ten columns where the water's top stands 9 rows over the meniscus, the gravel frame's x 300.
        let f = synth(30, 90, |x, y| if x < 10 && (21..30).contains(&y) { (Kind::FrontWater, 150.0, 0, 0, None) } else { front(y, 20) });
        let m = meniscus(&f);
        assert_eq!((m.get("max"), m.get("cols off"), m.get("max over")), (Some(12.0), Some(10.0), Some(9.0)));
    }

    /// Sea at depth from row 40 all across, flat 1, depth 1; `crest` its rows over that in some columns.
    fn sea(x: usize, y: usize, crest: impl Fn(usize, usize) -> Option<f32>) -> Px {
        match crest(x, y) {
            Some(d) => (Kind::Sea, 120.0, 1, 0, Some(d)),
            None if y >= 40 => (Kind::Sea, 80.0, 1, 0, Some(1.0)),
            None => SKY,
        }
    }

    #[test]
    fn a_crest_through_the_depth_is_a_fin_and_a_low_wave_is_nothing() {
        let wave = synth(60, 80, |x, y| sea(x, y, |x, y| ((20..26).contains(&x) && y >= 34).then_some(1.0)));
        assert_eq!(crests(&wave).get("px"), Some(0.0));
        let fin = synth(60, 80, |x, y| sea(x, y, |x, y| ((20..26).contains(&x) && y >= 10).then(|| (y - 10) as f32 / 8.0)));
        let m = crests(&fin);
        assert_eq!((m.get("cols"), m.get("rise"), m.get("fin cols")), (Some(6.0), Some(30.0), Some(6.0)));
        assert!(m.get("span").unwrap_or(0.0) >= 1.0);
    }

    #[test]
    fn a_sheet_standing_at_one_depth_is_a_slab_and_a_level_sea_is_not() {
        // A level sea in perspective: from row 40 down, depth falls from 2 flats a flat in 30 rows.
        let level = |_: usize, y: usize| if y >= 40 { (Kind::Sea, 80.0, 1, 0, Some(2.0 - (y - 40) as f32 / 30.0)) } else { SKY };
        assert_eq!(slabs(&synth(120, 100, level)).get("count"), Some(0.0));
        // A sheet 40 columns wide standing from row 10 to 60 at depth 1.5 over it: its face is a slab.
        let f = synth(120, 100, |x, y| if (40..80).contains(&x) && (10..60).contains(&y) { (Kind::Sea, 80.0, 1, 0, Some(1.5)) } else { level(x, y) });
        let m = slabs(&f);
        assert_eq!((m.get("count"), m.get("wide")), (Some(1.0), Some(40.0)));
        assert!(m.get("side").unwrap_or(0.0) >= 50.0);
        // A face too short or too narrow is not.
        let short = synth(120, 100, |x, y| if (40..80).contains(&x) && (25..40).contains(&y) { (Kind::Sea, 80.0, 1, 0, Some(1.5)) } else { level(x, y) });
        assert_eq!(slabs(&short).get("count"), Some(0.0));
        let thin = synth(120, 100, |x, y| if (40..42).contains(&x) && (10..60).contains(&y) { (Kind::Sea, 80.0, 1, 0, Some(1.5)) } else { level(x, y) });
        assert_eq!(slabs(&thin).get("count"), Some(0.0));
    }
}
