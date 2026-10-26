//! How deep a body goes and how fast it slows (ADR 0066, Measures), at 3 cm and 1.5 cm pixels: the depths in sand
//! against the X-ray measures, the decay in water against `m / (C rho A / 2)`, steel stopping a rifle round in a pixel.

mod common;
use common::{Grid, PIXELS_M, projectile, shoot, trace};
use jp_play::Matter;

/// A bed of `name` this deep, m, under 10 px of air; a round of `row` fired straight down into its middle at its
/// muzzle speed. Returns how deep its nose ended below the surface, m.
fn depth_into(name: &str, row: &str, bed_m: f32, s: f32) -> f32 {
    let r = projectile(row);
    let bed = (bed_m / s).ceil() as i32;
    let mut g = Grid::new(41, bed + 10, s, 9.81);
    g.fill(name, (0, 0), (41, bed));
    let (end, _) = shoot(&mut g, &r, (20.5, bed as f32 + 5.0), [0.0, -r.speed_m_s], 30);
    (bed as f32 - end[1]) * s
}

fn band(what: &str, got: f32, lo: f32, hi: f32) {
    eprintln!("{what}: {got:.4} in [{lo:.4}, {hi:.4}]");
    assert!(got >= lo && got <= hi, "{what}: {got} outside [{lo}, {hi}]");
}

#[test]
fn ball_7_62_into_sand_goes_126_mm() {
    for s in PIXELS_M {
        band(&format!("7.62 ball into sand at {s} m"), depth_into("sand", "7.62 M80", 1.0, s), 0.126 * 0.7, 0.126 * 1.3);
    }
}

#[test]
fn ap_7_62_into_sand_goes_198_mm() {
    for s in PIXELS_M {
        band(&format!("7.62 AP into sand at {s} m"), depth_into("sand", "7.62 M61", 1.0, s), 0.198 * 0.8, 0.198 * 1.2);
    }
}

#[test]
fn m855_into_sand_goes_8_to_18_cm() {
    for s in PIXELS_M {
        band(&format!("5.56 into sand at {s} m"), depth_into("sand", "5.56 M855", 1.0, s), 0.08, 0.18);
    }
}

#[test]
fn a_fragment_into_sand_goes_3_to_8_cm() {
    for s in PIXELS_M {
        let r = projectile("fragment");
        let bed = (0.5 / s).ceil() as i32;
        let mut g = Grid::new(41, bed + 10, s, 9.81);
        g.fill("sand", (0, 0), (41, bed));
        let (end, _) = shoot(&mut g, &r, (20.5, bed as f32 + 5.0), [0.0, -1500.0], 30);
        band(&format!("fragment into sand at {s} m"), (bed as f32 - end[1]) * s, 0.03, 0.08);
    }
}

/// Along a tank of water, level: the distance from the surface it went in at to where its speed is `1/e` of that
/// there, m, and its speed after `after_m` of water, m/s.
fn decay_in_water(row: &str, v0: f32, s: f32, after_m: f32) -> (f32, f32) {
    let r = projectile(row);
    let len = (3.0 / s).ceil() as i32;
    let mut g = Grid::new(len + 20, 21, s, 0.0);
    g.fill("water", (10, 0), (len + 10, 21));
    let path = trace(&g, &r, (2.0, 10.5), [v0, 0.0], 2.0e-6, 200_000);
    let entry = path.iter().find(|p| p[0] >= 10.0).copied().unwrap_or([10.0, 10.5, v0]);
    let at = |x: f32| path.iter().find(|p| (p[0] - entry[0]) * s >= x).map_or(0.0, |p| p[2]);
    let e = path.iter().find(|p| p[2] <= entry[2] / std::f32::consts::E).map_or(f32::INFINITY, |p| (p[0] - entry[0]) * s);
    (e, at(after_m))
}

#[test]
fn m855_in_water_falls_to_1_over_e_in_0_8_to_1_4_m() {
    for s in PIXELS_M {
        let (l, _) = decay_in_water("5.56 M855", 940.0, s, 0.0);
        band(&format!("5.56 decay length in water at {s} m"), l, 0.8, 1.4);
    }
}

/// The ADR's "stops within 0.5 m" came from the research doc's 6 cm decay length, which its own law does not give:
/// `m / (C rho A / 2)` is 0.21 m for 0.5 g at 4.5 mm. The law's length is the band, and past 0.5 m the fragment
/// carries under 1 % of its energy.
#[test]
fn a_fragment_in_water_spends_its_energy_within_half_a_metre() {
    for s in PIXELS_M {
        let (l, v) = decay_in_water("fragment", 1500.0, s, 0.5);
        band(&format!("fragment decay length in water at {s} m"), l, 0.21 * 0.8, 0.21 * 1.2);
        band(&format!("fragment energy share past 0.5 m at {s} m"), (v / 1500.0).powi(2), 0.0, 0.01);
    }
}

#[test]
fn steel_stops_a_rifle_round_inside_3_cm_and_takes_its_momentum() {
    for s in PIXELS_M {
        let r = projectile("5.56 M855");
        let mut g = Grid::new(41, 30, s, 0.0);
        g.fill("steel", (0, 0), (41, 20));
        let (end, h) = shoot(&mut g, &r, (20.5, 25.0), [0.0, -r.speed_m_s], 5);
        let depth = (20.0 - end[1]) * s;
        // The research's 1.5 to 2 cm in mild steel: inside one 3 cm pixel, two at 1.5 cm.
        band(&format!("5.56 into steel at {s} m, depth"), depth, 0.0, 0.03);
        let p0 = r.mass_kg * r.speed_m_s;
        let t = h.total;
        let ground = t.to_ground[1].abs() as f32;
        band(&format!("share of momentum to ground at {s} m"), ground / p0, 0.99, 1.0 + 1e-4);
        assert!(g.impulses.is_empty() && g.placed.is_empty(), "nothing loose was handed anything");
        assert_eq!(g.v_solver(), g.vmax);
    }
}
