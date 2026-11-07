use super::*;
use jp_base::rng::random_u64;

fn field(w: i32, h: i32, seed: u64) -> Vec<Parcel> {
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let e = (u64::from(y as u32) << 32) | u64::from(x as u32);
            let r = |p: u32| random_u64(seed, 0, e, p);
            if r(0) % 5 == 0 {
                continue;
            }
            let unit = |p: u32| (r(p) >> 40) as f32 / (1u64 << 24) as f32;
            let material = 1 + (r(1) % 3) as u16;
            let v = [unit(2) * 40.0 - 20.0, unit(3) * 40.0 - 20.0];
            out.push(Parcel::pixel(x, y, material, v, 2.0e5 + unit(4) * 3.0e6, r(5) % 1025));
        }
    }
    out
}

#[test]
fn off_by_default() {
    assert!(!ZoomDetail::default().enabled);
}

#[test]
fn refine_then_coarsen_gives_back_the_sums() {
    let kids = field(8, 8, 3).into_iter().filter(|p| p.material == 1).collect::<Vec<_>>();
    let mut level = kids;
    for _ in 0..3 {
        let mut groups: BTreeMap<(i32, i32), Vec<Parcel>> = BTreeMap::new();
        for p in level {
            groups.entry((p.bx.div_euclid(2), p.by.div_euclid(2))).or_default().push(p);
        }
        level = groups.values().filter_map(|g| coarsen(g)).collect();
    }
    assert_eq!(level.len(), 1);
    let top = level[0];
    let before = totals(&[top]);
    let mut down = vec![top];
    for _ in 0..3 {
        down = down.iter().flat_map(refine).collect();
    }
    assert!(down.iter().all(|p| p.level == 0 && p.units == 1));
    assert_eq!(totals(&down), before);
    let up = (0..3).fold(down, |level, _| {
        let mut groups: BTreeMap<(i32, i32), Vec<Parcel>> = BTreeMap::new();
        for p in level {
            groups.entry((p.bx.div_euclid(2), p.by.div_euclid(2))).or_default().push(p);
        }
        groups.values().filter_map(|g| coarsen(g)).collect()
    });
    assert_eq!(totals(&up), before);
}

/// The stage 1 test (ADR 0108): a field of three materials handed over 160 times as the view pans across it, zooms out
/// to a view three levels coarse and back. Every handover keeps units, momentum, heat, moisture and the first moment
/// exactly, per material; at the end, zoomed in over all of it, every parcel is at the play pixel again.
#[test]
fn mass_momentum_and_heat_are_exact_across_the_handover() {
    let (w, h) = (128, 80);
    let start = field(w, h, 11);
    let before = totals(&start);
    let cfg = ZoomDetail { enabled: true, ..ZoomDetail::default() };
    let mut parcels = start.clone();
    let (mut fewest, mut most, mut coarsest) = (usize::MAX, 0, 0);
    for step in 0..160 {
        let t = step as f32 / 159.0;
        let x0 = -40.0 + t * 140.0;
        let base_level = 3.0 * (1.0 - (2.0 * t - 1.0).abs());
        let view = View { x0, y0: 20.0, x1: x0 + 40.0, y1: 50.0, base_level };
        parcels = handover(&cfg, &view, parcels);
        assert_eq!(totals(&parcels), before, "step {step}");
        fewest = fewest.min(parcels.len());
        most = most.max(parcels.len());
        coarsest = coarsest.max(parcels.iter().map(|p| p.level).max().unwrap_or(0));
    }
    let all = View { x0: -1e4, y0: -1e4, x1: 1e4, y1: 1e4, base_level: 0.0 };
    parcels = handover(&cfg, &all, parcels);
    assert_eq!(totals(&parcels), before);
    assert!(parcels.iter().all(|p| p.level == 0));
    // The coarse levels keep the sums, not the shape; a block's parcels refined in turn keep its children within a unit
    // of each other, so refined back no pixel holds more than one unit.
    let mut per_pixel: BTreeMap<(i32, i32), u32> = BTreeMap::new();
    for p in &parcels {
        *per_pixel.entry((p.bx, p.by)).or_default() += p.units;
    }
    let crowded = per_pixel.values().filter(|&&u| u > 1).count();
    let fullest = per_pixel.values().copied().max().unwrap_or(0);
    println!(
        "zoom handover: {} pixels, parcels {fewest}..{most}, coarsest level {coarsest}, sums exact over 161 handovers; back at the play pixel {} pixels hold matter, {crowded} more than one unit, at most {fullest}",
        start.len(),
        per_pixel.len()
    );
    assert_eq!(crowded, 0);
    assert_eq!(per_pixel.len(), start.len());
    assert!(fewest < start.len() / 8, "zoomed out the field should be coarse: {fewest}");
    assert!(coarsest >= 3);
}

/// Along the distance from the view, the share of blocks that want the next level up rises across a band several
/// blocks wide, never in one step: the edge of the fine region is dithered, not a line.
#[test]
fn the_taper_is_a_band_not_a_line() {
    let cfg = ZoomDetail { enabled: true, ..ZoomDetail::default() };
    let view = View { x0: 0.0, y0: -1e4, x1: 0.0, y1: 1e4, base_level: 0.0 };
    let mut shares = Vec::new();
    for col in 0..(cfg.ramp_px as i32 / 2) {
        let coarse = (0..400).filter(|&row| wanted_level(&cfg, &view, col as f32 * 2.0 + 1.0, row as f32 * 2.0 + 1.0, (1, col, row), 0.0) >= 1).count();
        shares.push(coarse as f32 / 400.0);
    }
    let mixed = shares.iter().filter(|&&s| s > 0.1 && s < 0.9).count();
    println!("zoom taper: share wanting level 1 by 2 px column {shares:.2?}");
    assert!(mixed >= shares.len() / 2, "{mixed} of {} columns mixed", shares.len());
    for pair in shares.windows(2) {
        assert!(pair[1] >= pair[0] - 0.1 && pair[1] - pair[0] < 0.2, "{shares:?}");
    }
}

#[test]
fn a_block_of_too_many_materials_stays_fine() {
    let cfg = ZoomDetail { enabled: true, ..ZoomDetail::default() };
    let far = View { x0: 1e4, y0: 1e4, x1: 1e4, y1: 1e4, base_level: 6.0 };
    let crowd: Vec<Parcel> = (0..4).map(|i| Parcel::pixel(i % 2, i / 2, 1 + i as u16 % 2, [0.0; 2], 0.0, 0)).collect();
    let mixed: Vec<Parcel> = (0..2).flat_map(|y| (0..3).map(move |x| Parcel::pixel(x, y, 1 + (x + 3 * y) as u16, [0.0; 2], 0.0, 0))).collect();
    let two = handover(&cfg, &far, crowd);
    assert!(two.iter().all(|p| p.level == MAX_LEVEL), "{two:?}");
    let six = handover(&cfg, &far, mixed.clone());
    assert_eq!(totals(&six), totals(&mixed));
    assert!(six.iter().any(|p| p.level < MAX_LEVEL), "six materials in one block of 4: {six:?}");
}

/// A view nudged back and forth by less than the dead band hands nothing over after it first settles.
#[test]
fn a_small_nudge_hands_nothing_over() {
    let cfg = ZoomDetail { enabled: true, ..ZoomDetail::default() };
    let at = |x0: f32| View { x0, y0: 20.0, x1: x0 + 40.0, y1: 50.0, base_level: 1.5 };
    let mut parcels = handover(&cfg, &at(40.0), field(128, 80, 5));
    parcels = handover(&cfg, &at(43.0), parcels);
    let settled = handover(&cfg, &at(40.0), parcels);
    let mut again = settled.clone();
    for i in 0..20 {
        again = handover(&cfg, &at(if i % 2 == 0 { 43.0 } else { 40.0 }), again);
    }
    let back = handover(&cfg, &at(40.0), again);
    assert_eq!(back, settled);
}
