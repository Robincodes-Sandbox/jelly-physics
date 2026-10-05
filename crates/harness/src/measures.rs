//! Measures read particle positions in pixels and speeds in m/s, as the snapshot carries them. Each has a probe test
//! below built to make it fail if it lies (brief 9.1.7); `PROBED` lists the measures that have one.

pub const PROBED: &[&str] = &["front", "column_depth", "roughness", "heap_profile", "surface_profile", "packing", "flank_angle", "aspect", "stream_gap", "layer_order"];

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
    let right: Vec<(f32, f32)> =
        (peak_i..profile.len()).filter(|&i| band(profile[i])).map(|i| (i as f32, profile[i])).collect();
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
}
