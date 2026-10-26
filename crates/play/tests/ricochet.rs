//! Ricochet (ADR 0066, Measures): a body skips off a surface below a critical grazing angle and goes in above it.
//! Water against Johnson and Reid's `18 deg / sqrt(rho_p / rho_t)` (5.3 deg for lead), sand against Soliman's
//! about 7 deg for lead; both at 3 cm and 1.5 cm pixels.

mod common;
use common::{Grid, PIXELS_M, projectile, trace};

/// Whether a body of `row` at `speed` m/s, coming down onto a level bed of `name` at `deg` below the horizontal,
/// comes back out above it.
fn skips(name: &str, row: &str, speed: f32, deg: f32, s: f32) -> bool {
    let r = projectile(row);
    let (w, bed) = ((4.0 / s) as i32, (1.5 / s) as i32);
    let mut g = Grid::new(w, bed + 24, s, 0.0);
    g.fill(name, (0, 0), (w, bed));
    let a = deg.to_radians();
    // It meets the surface a quarter of the way along.
    let x0 = 2.0;
    let y0 = bed as f32 + 0.01 + a.tan() * (0.25 * w as f32 - x0);
    let path = trace(&g, &r, (x0, y0), [a.cos() * speed, -a.sin() * speed], 2.0e-6, 400_000);
    let last = path.last().copied().unwrap_or([x0, y0, 0.0]);
    let touched = path.iter().any(|p| p[1] < bed as f32 + 0.01);
    touched && last[1] >= bed as f32
}

/// The largest angle, in steps of a quarter degree from 1 to 30, at which it still skips.
fn critical(name: &str, row: &str, speed: f32, s: f32) -> f32 {
    (4..=120).map(|q| q as f32 * 0.25).take_while(|&d| skips(name, row, speed, d, s)).last().unwrap_or(0.0)
}

fn band(what: &str, got: f32, lo: f32, hi: f32) {
    eprintln!("{what}: {got:.2} in [{lo:.2}, {hi:.2}]");
    assert!(got >= lo && got <= hi, "{what}: {got} outside [{lo}, {hi}]");
}

#[test]
fn lead_skips_off_water_under_4_to_8_degrees() {
    for s in PIXELS_M {
        band(&format!("00 buck off water at {s} m, critical deg"), critical("water", "00 buck", 400.0, s), 4.0, 8.0);
        // A long round as the sphere of the same mass per presented area, `rho = 3 m / (2 A d)`: 38.6 t/m3 for M80.
        let r = projectile("7.62 M80");
        let jr = 18.0 / (1.5 * r.mass_kg / (r.area_m2() * r.diameter_m) / 1000.0).sqrt();
        band(&format!("7.62 ball off water at {s} m, critical deg"), critical("water", "7.62 M80", 845.0, s), 0.8 * jr, 1.2 * jr);
    }
}

#[test]
fn lead_skips_off_sand_under_5_to_10_degrees() {
    for s in PIXELS_M {
        band(&format!("00 buck off sand at {s} m, critical deg"), critical("sand", "00 buck", 400.0, s), 5.0, 10.0);
        band(&format!("7.62 ball off sand at {s} m, critical deg"), critical("sand", "7.62 M80", 845.0, s), 5.0, 10.0);
    }
}
