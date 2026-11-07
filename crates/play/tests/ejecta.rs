//! What the weapons throw against the reference (pixel-game-4#263, #264, docs/plans/ejecta.md): cohesionless matter
//! launched at the gravity regime's speeds for its crater (Housen and Holsapple 2011), as sqrt(g R), so it lands in the
//! same pixels at every world scale; a blast's throw no faster than the curtain's fast edge; the smoke the same
//! pixels across at every scale. Each case fires the weapon into a plain grid of the real material at x1, the game's
//! x2.5 and x10, the browser's tick order (`ejecta/scaled.rs`, shared with examples/ejecta.rs).

#[path = "ejecta/scaled.rs"]
mod scaled;

use jp_materials::Settings;
use jp_play::ejecta::{Row, SAND, WATER};
use scaled::{Case, run};

const SCALES: [f32; 3] = [1.0, 2.5, 10.0];
/// The reference band: a channel's median within a factor of two of the paper's for its crater (docs/plans/ejecta.md).
const MEDIAN_FACTOR: f32 = 2.0;
/// How far a gravity-regime channel's median over sqrt(g R) may move across the scales, a share of it: the draws are
/// the same at every scale, so only rounding moves it.
const SCALE_FREE: f32 = 0.05;

/// The launches of one channel, m/s.
fn speeds(c: &Case, channel: &str) -> Vec<f32> {
    let mut v: Vec<f32> = c.launches.iter().filter(|l| l.0 == channel).map(|l| l.1.hypot(l.2)).collect();
    v.sort_by(f32::total_cmp);
    v
}

fn at(v: &[f32], p: f32) -> f32 {
    v[((v.len() - 1) as f32 * p).round() as usize]
}

/// sqrt(g R) for the case's mean crater, m/s.
fn froude(c: &Case, k: f32, settings: &Settings) -> f32 {
    let r_px = c.radius.iter().sum::<f32>() / c.radius.len().max(1) as f32;
    (settings.gravity_m_s2 * r_px * 0.015 * k).sqrt()
}

/// A channel's median and p95 over sqrt(g R) at each scale, checked against `row`: the median in the band and the
/// same at every scale, the p95 no faster than the paper's.
fn gravity_regime(weapon: &str, target: &str, channel: &str, row: Row, scale_free: bool) {
    let settings = Settings::builtin().unwrap();
    let mut medians = Vec::new();
    for k in SCALES {
        let c = run(weapon, target, k, &settings);
        let v = speeds(&c, channel);
        assert!(!v.is_empty(), "{weapon} into {target} at x{k}: no {channel}");
        let gr = froude(&c, k, &settings);
        let (med, p95) = (at(&v, 0.5) / gr, at(&v, 0.95) / gr);
        println!("{weapon} into {target} x{k} {channel}: n {} median {med:.3} p95 {p95:.3} sqrt(gR), paper {:.3} {:.3}", v.len(), row.median(), row.p95());
        assert!(med > row.median() / MEDIAN_FACTOR && med < row.median() * MEDIAN_FACTOR, "{weapon} into {target} x{k} {channel}: median {med}");
        assert!(p95 <= row.p95(), "{weapon} into {target} x{k} {channel}: p95 {p95}");
        medians.push(med);
    }
    if scale_free {
        let (lo, hi) = medians.iter().fold((f32::MAX, 0.0f32), |(a, b), &m| (a.min(m), b.max(m)));
        assert!(hi - lo <= SCALE_FREE * hi, "{weapon} into {target} {channel}: medians {medians:?} move with the scale");
    }
}

#[test]
fn a_rounds_spray_in_sand_leaves_at_the_papers_speeds_at_every_scale() {
    gravity_regime("rifle", "sand", "frag", SAND, true);
    gravity_regime("pistol", "soil", "frag", SAND, true);
}

#[test]
fn a_rounds_splash_leaves_at_the_papers_speeds_at_every_scale() {
    gravity_regime("rifle", "water", "frag", WATER, true);
    gravity_regime("grenade", "water", "frag", WATER, true);
}

/// The solver's share of the splash: its outward part held to the median, the forward part the round's momentum going
/// on into the water, so the whole is in the band but not scale-free.
#[test]
fn the_pushed_water_is_in_the_band() {
    gravity_regime("rifle", "water", "pushed", WATER, false);
}

/// A blast heaves all it throws at one speed, no faster than the fast edge of sand's curtain for its crater.
#[test]
fn a_blast_throws_no_faster_than_the_curtain() {
    let settings = Settings::builtin().unwrap();
    for target in ["sand", "soil", "water"] {
        for k in SCALES {
            let c = run("charge", target, k, &settings);
            let v = speeds(&c, "kicked");
            let top = v.last().copied().unwrap_or(0.0) / froude(&c, k, &settings);
            println!("charge into {target} x{k}: n {} fastest {top:.3} sqrt(gR), curtain {:.3}", v.len(), SAND.p95());
            assert!(!v.is_empty() && top <= SAND.p95() * (1.0 + 1e-3), "charge into {target} x{k}: {top}");
        }
    }
}

/// The muzzle's cloud and the strike's puff are the same pixels across at every scale (the cloud goes as the cube
/// root of the propellant, which goes as k^3).
#[test]
fn the_smoke_is_the_same_pixels_at_every_scale() {
    let settings = Settings::builtin().unwrap();
    for weapon in ["rifle", "pistol"] {
        let radii: Vec<Vec<f32>> = SCALES
            .iter()
            .map(|&k| {
                let c = run(weapon, "sand", k, &settings);
                ["muzzle", "impact"].iter().map(|src| c.puffs.iter().filter(|p| p.0 == *src).map(|p| p.1).fold(0.0, f32::max)).collect()
            })
            .collect();
        println!("{weapon}: muzzle and impact puff radius px at {SCALES:?}: {radii:?}");
        for r in &radii {
            assert!(r.iter().all(|&x| x > 0.0), "{weapon}: a puff missing, {radii:?}");
            for (a, b) in r.iter().zip(&radii[0]) {
                assert!((a - b).abs() <= 1e-3 * b, "{weapon}: puffs {radii:?} move with the scale");
            }
        }
    }
}
