//! Measures read particle positions in pixels and speeds in m/s, as the snapshot carries them. Each has a probe test
//! below built to make it fail if it lies (brief 9.1.7); `PROBED` lists the measures that have one.

pub const PROBED: &[&str] = &[
    "front",
    "column_depth",
    "roughness",
    "heap_profile",
    "surface_profile",
    "packing",
    "flank_angle",
    "aspect",
    "stream_gap",
    "layer_order",
    "holes",
    "density",
];

/// Density of the band `y0..y1` of a column `width_px` wide, kg/m3, each pixel a cube of side `pixel_m`. A particle
/// counts by how much of its pixel-tall span `y - 0.5..y + 0.5` lies in the band, so a band does not read a whole row
/// more or less as rows of compacted particles slide past its edges.
pub fn density(py: &[f32], mass_kg: &[f32], y0: f32, y1: f32, width_px: f32, pixel_m: f32) -> f32 {
    let inside: f32 = py.iter().zip(mass_kg).map(|(&y, &m)| m * ((y + 0.5).min(y1) - (y - 0.5).max(y0)).max(0.0)).sum();
    inside / ((y1 - y0).max(1.0) * width_px.max(1.0) * pixel_m.powi(3))
}

/// Right edge of the rightmost pixel column holding at least `min_count` particles below `max_y`.
/// A lone droplet thrown ahead of the front is not the front.
pub fn front(px: &[f32], py: &[f32], max_y: f32, min_count: usize) -> f32 {
    let mut cols: std::collections::BTreeMap<i32, usize> = Default::default();
    for k in 0..px.len() {
        if py[k] < max_y {
            *cols.entry(px[k].floor() as i32).or_default() += 1;
        }
    }
    cols.iter().rev().find(|(_, n)| **n >= min_count).map(|(x, _)| (*x + 1) as f32).unwrap_or(0.0)
}

/// Depth of matter over columns x0..x1 in pixels, by volume (particles per column), so spray does not count as
/// height above a gap.
pub fn column_depth(px: &[f32], x0: f32, x1: f32) -> f32 {
    let n = px.iter().filter(|&&x| x >= x0 && x < x1).count();
    n as f32 / (x1 - x0)
}

/// Particle counts per column over x0..x1, counting only particles slower than `rest_m_s`.
pub fn heap_profile(px: &[f32], speed: &[f32], x0: i32, x1: i32, rest_m_s: f32) -> Vec<f32> {
    let mut h = vec![0.0f32; (x1 - x0).max(0) as usize];
    for k in 0..px.len() {
        let x = px[k].floor() as i32;
        if x >= x0 && x < x1 && speed[k] < rest_m_s {
            h[(x - x0) as usize] += 1.0;
        }
    }
    h
}

/// Height of the top resting particle per column over x0..x1, in pixels above `floor_y`: the heap's surface as it is
/// seen, which a column count undercounts when the heap is loose. Columns with nothing at rest read 0.
pub fn surface_profile(px: &[f32], py: &[f32], speed: &[f32], x0: i32, x1: i32, floor_y: f32, rest_m_s: f32) -> Vec<f32> {
    let mut h = vec![0.0f32; (x1 - x0).max(0) as usize];
    for k in 0..px.len() {
        let x = px[k].floor() as i32;
        if x >= x0 && x < x1 && speed[k] < rest_m_s {
            let c = &mut h[(x - x0) as usize];
            *c = c.max(py[k] - floor_y + 0.5);
        }
    }
    h
}

/// Particles per pixel of area under the surface: 1 is the packing a pour starts with, below it the heap is loose.
pub fn packing(counts: &[f32], surface: &[f32]) -> f32 {
    let area: f32 = surface.iter().sum();
    if area == 0.0 { 0.0 } else { counts.iter().sum::<f32>() / area }
}

/// Mean height in pixels of each listed material's particles; NaN for one with none.
pub fn mean_heights(py: &[f32], material: &[u16], ids: &[u16]) -> Vec<f32> {
    ids.iter()
        .map(|&id| {
            let (sum, n) = py.iter().zip(material).filter(|p| *p.1 == id).fold((0.0f64, 0u32), |a, (&y, _)| (a.0 + f64::from(y), a.1 + 1));
            if n == 0 { f32::NAN } else { (sum / f64::from(n)) as f32 }
        })
        .collect()
}

/// Pairs of layers (density, mean height) where the denser one sits higher: 0 is stable stratification.
pub fn layer_inversions(layers: &[(f32, f32)]) -> f32 {
    let mut n = 0;
    for (i, a) in layers.iter().enumerate() {
        for b in &layers[i + 1..] {
            if a.0 != b.0 && (a.0 > b.0) == (a.1 > b.1) {
                n += 1;
            }
        }
    }
    n as f32
}

/// Standard deviation of column heights over the columns, in pixels.
pub fn roughness(profile: &[f32]) -> f32 {
    let n = profile.len().max(1) as f32;
    let mean = profile.iter().sum::<f32>() / n;
    (profile.iter().map(|h| (h - mean) * (h - mean)).sum::<f32>() / n).sqrt()
}

fn slope(points: &[(f32, f32)]) -> Option<f32> {
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f32;
    let (mx, my) = points.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let (mut num, mut den) = (0.0, 0.0);
    for (x, y) in points {
        num += (x - mx) * (y - my);
        den += (x - mx) * (x - mx);
    }
    (den > 0.0).then(|| num / den)
}

/// Angles of the heap's left and right flanks in degrees, fitted between 15 and 85 percent of the peak height.
pub fn flank_angles(profile: &[f32]) -> Option<(f32, f32)> {
    let (peak_i, peak) = profile.iter().enumerate().fold((0, 0.0f32), |a, (i, &h)| if h > a.1 { (i, h) } else { a });
    if peak < 4.0 {
        return None;
    }
    let band = |h: f32| h >= 0.15 * peak && h <= 0.85 * peak;
    let left: Vec<(f32, f32)> = (0..peak_i).filter(|&i| band(profile[i])).map(|i| (i as f32, profile[i])).collect();
    let right: Vec<(f32, f32)> = (peak_i..profile.len()).filter(|&i| band(profile[i])).map(|i| (i as f32, profile[i])).collect();
    Some((slope(&left)?.abs().atan().to_degrees(), slope(&right)?.abs().atan().to_degrees()))
}

/// Peak height over the half-width of the base (columns at least a tenth of the peak): a spire scores high.
pub fn aspect(profile: &[f32]) -> f32 {
    let peak = profile.iter().fold(0.0f32, |a, &h| a.max(h));
    let base = profile.iter().filter(|&&h| h >= 0.1 * peak).count() as f32;
    if base == 0.0 { 0.0 } else { peak / (0.5 * base) }
}

/// The largest vertical gap between consecutive particles in a window, in pixels; a continuous stream scores about 1.
pub fn stream_gap(px: &[f32], py: &[f32], x0: f32, x1: f32, y0: f32, y1: f32) -> f32 {
    let mut ys: Vec<f32> = (0..px.len()).filter(|&k| px[k] >= x0 && px[k] < x1 && py[k] >= y0 && py[k] < y1).map(|k| py[k]).collect();
    if ys.is_empty() {
        return y1 - y0;
    }
    ys.sort_by(f32::total_cmp);
    let mut gap = (ys[0] - y0).max(y1 - ys[ys.len() - 1]);
    for w in ys.windows(2) {
        gap = gap.max(w[1] - w[0]);
    }
    gap
}

/// How evenly matter fills its body, on cells of `cell` pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// Fraction of the cells enclosed by matter (occupied cells somewhere left, right, above and below) that are empty.
    pub holes: f32,
    /// Coefficient of variation of the count over cells whose eight neighbours are all occupied.
    pub spread: f32,
    /// Pixels of body (cells occupied or enclosed) per particle: 1 at the packing a scene starts with, above it the
    /// matter has gained volume.
    pub area_per_particle: f32,
}

/// Incompressible liquid at rest scores holes 0, a small spread and an area per particle of 1 (plus its surface row).
pub fn holes(px: &[f32], py: &[f32], cell: f32) -> Spacing {
    let (mut w, mut h) = (0usize, 0usize);
    let at = |x: f32| (x / cell).floor().max(0.0) as usize;
    for k in 0..px.len() {
        w = w.max(at(px[k]) + 1);
        h = h.max(at(py[k]) + 1);
    }
    let mut n = vec![0u32; w * h];
    for k in 0..px.len() {
        n[at(py[k]) * w + at(px[k])] += 1;
    }
    let (mut row, mut col) = (vec![(usize::MAX, 0usize); h], vec![(usize::MAX, 0usize); w]);
    for y in 0..h {
        for x in 0..w {
            if n[y * w + x] > 0 {
                row[y] = (row[y].0.min(x), row[y].1.max(x));
                col[x] = (col[x].0.min(y), col[x].1.max(y));
            }
        }
    }
    let (mut enclosed, mut empty, mut body) = (0u32, 0u32, 0u32);
    let (mut s1, mut s2, mut m) = (0.0f64, 0.0f64, 0u32);
    for y in 0..h {
        for x in 0..w {
            let c = n[y * w + x];
            let inside = row[y].0 < x && x < row[y].1 && col[x].0 < y && y < col[x].1;
            body += u32::from(c > 0 || inside);
            if row[y].0 < x && x < row[y].1 && col[x].0 < y && y < col[x].1 {
                enclosed += 1;
                empty += u32::from(c == 0);
            }
            if x > 0 && y > 0 && x + 1 < w && y + 1 < h && (0..9).all(|i| n[(y + i / 3 - 1) * w + x + i % 3 - 1] > 0) {
                s1 += f64::from(c);
                s2 += f64::from(c) * f64::from(c);
                m += 1;
            }
        }
    }
    let frac = if enclosed == 0 { 0.0 } else { empty as f32 / enclosed as f32 };
    let cv = if m == 0 {
        0.0
    } else {
        let mean = s1 / f64::from(m);
        ((s2 / f64::from(m) - mean * mean).max(0.0).sqrt() / mean) as f32
    };
    let area = body as f32 * cell * cell / px.len().max(1) as f32;
    Spacing { holes: frac, spread: cv, area_per_particle: area }
}

#[cfg(test)]
mod probes {
    use super::*;

    fn block(x0: i32, x1: i32, y0: i32, y1: i32) -> (Vec<f32>, Vec<f32>) {
        let (mut px, mut py) = (vec![], vec![]);
        for y in y0..y1 {
            for x in x0..x1 {
                px.push(x as f32 + 0.5);
                py.push(y as f32 + 0.5);
            }
        }
        (px, py)
    }

    #[test]
    fn density_reads_packing_not_rows() {
        // One particle a column, rows 1 px apart (loose) or 0.95 px (5 % compacted): a band read at any offset gives
        // 300 and 315.8 within 0.5 %, where a count of whole rows would jump by a row, 5 %.
        let s = 0.015f32;
        let m = 300.0 * s.powi(3);
        for (gap, want) in [(1.0f32, 300.0f32), (0.95, 300.0 / 0.95)] {
            let py: Vec<f32> = (0..200).map(|i| 0.5 + i as f32 * gap).collect();
            let mass = vec![m; py.len()];
            for k in 0..10 {
                let y0 = 40.0 + k as f32 * 0.13;
                let d = density(&py, &mass, y0, y0 + 20.0, 1.0, s);
                assert!((d / want - 1.0).abs() < 0.005, "gap {gap} at {y0}: {d}");
            }
        }
    }

    #[test]
    fn front_ignores_a_droplet_ahead() {
        let (mut px, mut py) = block(0, 50, 0, 10);
        px.push(120.5);
        py.push(1.5);
        assert_eq!(front(&px, &py, 20.0, 2), 50.0);
    }

    #[test]
    fn column_depth_reads_volume_not_spray_height() {
        let (mut px, mut py) = block(0, 10, 0, 30);
        px.push(5.5);
        py.push(90.0);
        assert!((column_depth(&px, 4.0, 6.0) - 30.5).abs() < 1e-3);
    }

    fn triangle(angle_deg: f32, half: usize) -> Vec<f32> {
        let t = angle_deg.to_radians().tan();
        (0..2 * half).map(|i| ((half as f32 - (i as f32 + 0.5 - half as f32).abs()) * t).max(0.0).round()).collect()
    }

    #[test]
    fn flank_angle_reads_a_known_heap() {
        for a in [25.0, 33.0, 40.0] {
            let (l, r) = flank_angles(&triangle(a, 60)).unwrap();
            assert!((l - a).abs() < 1.0 && (r - a).abs() < 1.0, "{a}: {l} {r}");
        }
    }

    #[test]
    fn aspect_flags_a_spire_and_passes_a_heap() {
        let heap = triangle(33.0, 60);
        let mut spire = vec![0.0; 120];
        for (i, h) in spire.iter_mut().enumerate().skip(55).take(10) {
            *h = 60.0 - (i as f32 - 59.5).abs() * 2.0;
        }
        assert!(aspect(&heap) < 0.8);
        assert!(aspect(&spire) > 5.0);
    }

    #[test]
    fn heap_profile_skips_grains_in_flight() {
        let (px, _) = block(0, 4, 0, 5);
        let mut speed = vec![0.0; px.len()];
        speed[0] = 3.0;
        let h = heap_profile(&px, &speed, 0, 4, 0.1);
        assert_eq!(h, vec![4.0, 5.0, 5.0, 5.0]);
    }

    #[test]
    fn surface_reads_height_through_a_loose_heap() {
        // A column of five particles at every other pixel stands ten pixels high but counts five.
        let px = vec![0.5; 5];
        let py: Vec<f32> = (0..5).map(|i| 2.0 * i as f32 + 0.5).collect();
        let speed = vec![0.0; 5];
        let s = surface_profile(&px, &py, &speed, 0, 1, 0.0, 0.1);
        assert_eq!(s, vec![9.0]);
        let c = heap_profile(&px, &speed, 0, 1, 0.1);
        assert!((packing(&c, &s) - 5.0 / 9.0).abs() < 1e-6);
        let (bx, by) = block(0, 4, 0, 6);
        let sb = surface_profile(&bx, &by, &vec![0.0; bx.len()], 0, 4, 0.0, 0.1);
        assert_eq!(sb, vec![6.0; 4]);
        assert_eq!(packing(&heap_profile(&bx, &vec![0.0; bx.len()], 0, 4, 0.1), &sb), 1.0);
    }

    #[test]
    fn layer_order_counts_each_denser_layer_above_a_lighter_one() {
        let stable = [(2700.0, 5.0), (1100.0, 15.0), (1000.0, 25.0), (830.0, 35.0)];
        assert_eq!(layer_inversions(&stable), 0.0);
        let one = [(2700.0, 5.0), (1100.0, 25.0), (1000.0, 15.0), (830.0, 35.0)];
        assert_eq!(layer_inversions(&one), 1.0);
        let upside_down = [(2700.0, 35.0), (1100.0, 25.0), (1000.0, 15.0), (830.0, 5.0)];
        assert_eq!(layer_inversions(&upside_down), 6.0);
        let h = mean_heights(&[1.0, 3.0, 10.0], &[2, 2, 5], &[2, 5, 7]);
        assert_eq!(h[..2], [2.0, 10.0]);
        assert!(h[2].is_nan());
    }

    #[test]
    fn roughness_of_flat_and_wavy() {
        assert_eq!(roughness(&[5.0; 20]), 0.0);
        let wavy: Vec<f32> = (0..20).map(|i| if i % 2 == 0 { 4.0 } else { 6.0 }).collect();
        assert!((roughness(&wavy) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn stream_gap_sees_a_break() {
        let ys: Vec<f32> = (0..20).map(|i| i as f32 + 0.5).chain((30..50).map(|i| i as f32 + 0.5)).collect();
        let xs = vec![0.5; ys.len()];
        assert!((stream_gap(&xs, &ys, 0.0, 1.0, 0.0, 50.0) - 11.0).abs() < 1e-4); // centre to centre across ten empty pixels
        let ys: Vec<f32> = (0..50).map(|i| i as f32 + 0.5).collect();
        assert!(stream_gap(&xs[..1].repeat(50), &ys, 0.0, 1.0, 0.0, 50.0) <= 1.0);
    }

    #[test]
    fn holes_sees_voids_and_clumps() {
        let (px, py) = block(0, 40, 0, 40);
        assert_eq!(holes(&px, &py, 2.0), Spacing { holes: 0.0, spread: 0.0, area_per_particle: 1.0 });
        // Every particle in a 4x4 patch removed: 4 of the 400 cells, all enclosed.
        let keep: Vec<usize> = (0..px.len()).filter(|&k| !(px[k] > 20.0 && px[k] < 24.0 && py[k] > 20.0 && py[k] < 24.0)).collect();
        let (hx, hy): (Vec<f32>, Vec<f32>) = keep.iter().map(|&k| (px[k], py[k])).unzip();
        let f = holes(&hx, &hy, 2.0).holes;
        assert!(f > 0.0 && f < 0.02, "{f}");
        // A checkerboard of emptied cells over the middle 12x12: 72 holes in 18x18 enclosed cells.
        let board = |x: f32, y: f32| (8.0..32.0).contains(&x) && (8.0..32.0).contains(&y) && ((x / 2.0) as i32 + (y / 2.0) as i32) % 2 == 0;
        let (bx, by): (Vec<f32>, Vec<f32>) = (0..px.len()).filter(|&k| !board(px[k], py[k])).map(|k| (px[k], py[k])).unzip();
        let sp = holes(&bx, &by, 2.0);
        let f = sp.holes;
        // The body keeps its area while it loses a ninth of its particles (72 cells of 4 of 1600).
        assert!((sp.area_per_particle - 1600.0 / (1600.0 - 288.0)).abs() < 1e-4, "{sp:?}");
        assert!((f - 72.0 / 324.0).abs() < 1e-6, "{f}");
        // Every other cell doubled: counts of 8 and 4, a spread of a third, no holes.
        let (mut dx, mut dy) = (px.clone(), py.clone());
        for k in 0..px.len() {
            if ((px[k] / 2.0) as i32 + (py[k] / 2.0) as i32) % 2 == 0 {
                dx.push(px[k]);
                dy.push(py[k]);
            }
        }
        let sp = holes(&dx, &dy, 2.0);
        assert!(sp.holes == 0.0 && (sp.spread - 1.0 / 3.0).abs() < 0.01, "{sp:?}");
    }
}
