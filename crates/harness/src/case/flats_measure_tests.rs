//! Tests of the flats measures on hand-built samples.

use super::*;

const S: f32 = 0.015;

fn part(f: i32, x: f32, y: f32, m: u16) -> ([f32; 4], u16) {
    let wy = (y + WALL as f32 + (f * 256) as f32) * S;
    ([(x + WALL as f32) * S, wy, 0.0, 0.0], m)
}

fn sample<'a>(parts: &'a [([f32; 4], u16)], surf: &'a [[u32; WORDS]], slopes: &'a [f32]) -> Sample<'a> {
    Sample {
        flats: 3,
        cols: 408,
        stride: 256,
        origin: [0, 0],
        pixel_m: S,
        spacing_m: 1.0,
        parts,
        surf,
        slopes,
        water: 1,
        held: &[],
        vmax: 0.0,
        substeps: 1,
        costs: &[],
        asleep: &[],
        rest_cells: 0,
        beans: &[],
        band_top_m: f32::INFINITY,
    }
}

#[test]
fn matter_counts_back_particles_as_front_ones() {
    let parts = [part(0, 10.5, 0.5, 2), part(1, 10.5, 0.5, 2), part(2, 3.5, 0.5, 2), part(1, 3.5, 0.5, 1)];
    let s = sample(&parts, &[], &[]);
    let m = |flat| take("matter", &s, &Filter { material: Some(2), flat, region: None }).unwrap();
    assert_eq!((m(None), m(Some(0)), m(Some(1))), (9.0, 1.0, 4.0));
    let share = take("share", &s, &Filter { material: Some(2), flat: Some(1), region: None }).unwrap();
    assert!((share - 4.0 / 9.0).abs() < 1e-9);
}

/// Water that soaks into a grain is in the grain's pores: the water's amount and the whole's stay, the grain's own is
/// its particles alone (pixel-game-4#516).
#[test]
fn matter_soaked_into_a_grain_is_still_counted() {
    let half = (1 << 24) | (1 << 22);
    let (free, soaked) = ([part(1, 3.5, 0.5, 2), part(1, 4.5, 0.5, 2), part(1, 3.5, 1.5, 1)], [part(1, 3.5, 0.5, 2), part(1, 4.5, 0.5, 2)]);
    let count = |parts: &[([f32; 4], u16)], held: &[u32], material| {
        let s = Sample { held, ..sample(parts, &[], &[]) };
        take("matter", &s, &Filter { material, ..Filter::default() }).unwrap()
    };
    for (material, amount) in [(None, 12.0), (Some(1), 4.0), (Some(2), 8.0)] {
        assert_eq!(count(&free, &[], material), amount);
        assert_eq!(count(&soaked, &[half, half], material), amount);
    }
}

#[test]
fn level_ignores_a_drop_over_the_sea() {
    let mut parts = Vec::new();
    for x in 0..20 {
        for y in 0..(if x < 10 { 12 } else { 14 }) {
            parts.push(part(1, x as f32 + 0.5, y as f32 + 0.5, 1));
        }
    }
    parts.push(part(1, 3.5, 40.5, 1));
    let s = sample(&parts, &[], &[]);
    let f = Filter { flat: Some(1), ..Filter::default() };
    assert_eq!(take("level_px", &s, &f).unwrap(), 14.0);
    assert_eq!(take("level_spread_px", &s, &f).unwrap(), 2.0);
    assert!(take("level_px", &s, &Filter::default()).unwrap().is_nan());
}

#[test]
fn heap_depth_follows_the_slices() {
    // A heap 10 rows tall on flat 1, falling off in depth: slice s is s/8 of a flat from it.
    let mut surf = vec![[0u32; WORDS]; 5 * 408];
    for sl in 0..SLICES {
        surf[408 + 200][HEAPS + 2 * sl] = (10.0 * (1.0 - sl as f32 / 4.0)).max(0.0).to_bits();
    }
    let s = sample(&[], &surf, &[]);
    let f = Filter::default();
    assert_eq!(take("heap_depth", &s, &f).unwrap(), 1.0);
    assert_eq!(take("heap_peak_px", &s, &f).unwrap(), 20.0);
}

#[test]
fn look_columns_name_a_material_by_its_slope() {
    let mut surf = vec![[0u32; WORDS]; 5 * 408];
    for c in 100..130 {
        surf[408 + c][0] = 30;
        surf[408 + c][9] = 0.22f32.to_bits();
    }
    let slopes = [0.0, 0.0, 0.22];
    let parts: Vec<_> = (90..150).flat_map(|x| [part(1, x as f32 + 0.5, 0.5, 2), part(1, x as f32 + 0.5, 1.5, 2)]).collect();
    let s = sample(&parts, &surf, &slopes);
    let f = Filter { material: Some(2), flat: Some(1), region: None };
    assert_eq!(take("look_columns", &s, &f).unwrap(), 30.0);
    assert_eq!(take("columns", &s, &f).unwrap(), 60.0);
    assert_eq!(take("look_columns_share", &s, &f).unwrap(), 0.5);
}

#[test]
fn phantom_sea_is_look_water_over_dry_ground() {
    // Columns 0..10 water 12 deep, 10..20 soil 6 deep; the look puts a sea at 12 over all twenty, and a sea at 2
    // over columns 20..30, which hold no particles (rock, terrain) and are left out.
    // Column 4 is soil 6 deep under one drop of water, no run of it: in a sea, so not a phantom.
    let mut parts = vec![part(0, 4.5, 11.5, 1)];
    for x in 0..20 {
        let (deep, m) = match x {
            4 => (6, 2),
            0..10 => (12, 1),
            _ => (6, 2),
        };
        for y in 0..deep {
            parts.push(part(0, x as f32 + 0.5, y as f32 + 0.5, m));
        }
    }
    let mut surf = vec![[0u32; WORDS]; 5 * 408];
    for s in surf.iter_mut().take(408) {
        s[2] = (-1.0f32).to_bits();
    }
    for c in 0..30 {
        surf[WALL as usize + c][2] = (WALL as f32 + if c < 20 { 12.0 } else { 2.0 }).to_bits();
        surf[WALL as usize + c][0] = u32::from(c < 25);
    }
    let s = sample(&parts, &surf, &[]);
    let f = Filter { flat: Some(0), ..Filter::default() };
    // The first dry column beside the water is the shore's, judged with its wet neighbours.
    assert_eq!(take("look_sea_phantom", &s, &f).unwrap(), 9.0 / 20.0);
    assert_eq!(take("look_level_miss", &s, &f).unwrap(), 0.0);
}

#[test]
fn depth_excess_is_a_pile_over_its_neighbours_less_spacing_times_repose() {
    // A column of grains 40 of flat 1's pixels tall, 1.2 m at twice the front's scale, between bare flats a metre away.
    let parts: Vec<_> = (0..40).map(|y| part(1, 100.5, y as f32 + 0.5, 2)).collect();
    let slopes = [0.0, 0.0, 0.5];
    let s = sample(&parts, &[], &slopes);
    let e = take("depth_excess_m", &s, &Filter { material: Some(2), flat: None, region: None }).unwrap();
    assert!((e - (40.0 * 2.0 * f64::from(S) - 0.5)).abs() < 1e-5, "{e}");
}

#[test]
fn hollow_counts_gaps_of_a_run_and_more() {
    // Column 0: 20 rows of water with a 2-row gap (porosity) and a 5-row gap (a hollow); column 1: full, 20 rows.
    let mut parts = Vec::new();
    for y in 0..20 {
        if !(4..6).contains(&y) && !(10..15).contains(&y) {
            parts.push(part(0, 0.5, y as f32 + 0.5, 1));
        }
        parts.push(part(0, 1.5, y as f32 + 0.5, 1));
    }
    let s = sample(&parts, &[], &[]);
    let f = Filter { flat: Some(0), region: Some([0, 0, 2, 256]), ..Filter::default() };
    assert_eq!(take("hollow_px", &s, &f).unwrap(), 5.0);
    assert!((take("hollow_share", &s, &f).unwrap() - 5.0 / 40.0).abs() < 1e-9);
    // Behind the front a cell stands for WORLD^2 front pixels.
    let back: Vec<_> = parts.iter().map(|(p, m)| ([p[0], p[1] + 256.0 * S, p[2], p[3]], *m)).collect();
    let s = sample(&back, &[], &[]);
    assert_eq!(take("hollow_px", &s, &Filter { flat: Some(1), ..f }).unwrap(), 5.0 * f64::from(WORLD * WORLD));
}
