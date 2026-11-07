//! The weapons scale with the world (ADR 0110, pixel-game-4#281): the rpg and the launcher at world scale k are the
//! x1 rounds taken by the laws (lengths k, masses and charges k^3, speeds and times sqrt(k)), so what they dig is the
//! same pixels at every scale where the matter has no strength, and in a solid never less than at x1. Each case fires
//! four rounds straight down from 40 px into a plain grid of the real material (`ejecta/scaled.rs`).
//!
//! The exponents: a charge's energy goes as k^3 and so does each pixel's cost (its cratering energy a cubic metre
//! times s^3), with the vent and crack lengths k, so a blast's crater is the same pixels to the pixel. A round's
//! kinetic energy goes as m v^2, k^4, against the same k^3 cost: in a solid (the strength regime) the bore and the
//! cells it breaks grow. Energy-limited, a crater's volume goes as E / Y (Housen and Holsapple 2011, strength regime),
//! k^4 m^3, so k^(4/3) m across and k^(1/3) px; the pixels it covers in the slab go as k^(2/3). A shot that is part
//! blast and part bore lands between 1 and k^(2/3) times x1's pixels. Grains and liquids are in the gravity regime:
//! the same pixels.

#[path = "ejecta/scaled.rs"]
mod scaled;

use jp_materials::Settings;
use scaled::{SHOTS, run_aimed};

/// x1, the game's x2.5, x4 and x10: the scale menu's steps up to the drawn tank's.
const SCALES: [f32; 4] = [1.0, 2.5, 4.0, 10.0];
/// The gravity regime's band, a share: the same draws at every scale, so only rounding to pixels moves it.
const GRAVITY_BAND: f32 = 0.05;
/// A solid's lower band, a share under x1: the same blast crater, less the rounding of a few cells.
const SOLID_FLOOR: f32 = 0.9;

/// Pixels dug a shot, over the case's four, each fired straight down from 40 px over the ground (as the platforms
/// films fire onto a platform).
fn dug(weapon: &str, target: &str, k: f32, settings: &Settings) -> f32 {
    run_aimed(weapon, target, k, settings, std::f32::consts::FRAC_PI_2).dug.len() as f32 / SHOTS.len() as f32
}

#[test]
fn the_rpg_and_the_launcher_dig_the_same_pixels_at_every_scale() {
    let settings = Settings::builtin().unwrap();
    let mut misses = vec![];
    for weapon in ["rpg", "launcher"] {
        for (target, solid) in [("concrete", true), ("brick", true), ("sand", false)] {
            let x1 = dug(weapon, target, 1.0, &settings);
            assert!(x1 >= 8.0, "{weapon} into {target} at x1 digs {x1} px a shot");
            for k in SCALES[1..].iter().copied() {
                let r = dug(weapon, target, k, &settings) / x1;
                eprintln!("{weapon} {target} x{k}: {r:.2} of x1's {x1:.0} px");
                let ok = if solid { (SOLID_FLOOR..=k.powf(2.0 / 3.0)).contains(&r) } else { (r - 1.0).abs() <= GRAVITY_BAND };
                if !ok {
                    misses.push(format!("{weapon} {target} x{k}: {r:.2} of x1's {x1:.0} px"));
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

/// The charge alone, on the slider's law (k^3): its crater in concrete and in sand the same pixels at every scale.
#[test]
fn a_charge_digs_the_same_pixels_at_every_scale() {
    let settings = Settings::builtin().unwrap();
    for target in ["concrete", "sand"] {
        let x1 = dug("charge", target, 1.0, &settings);
        assert!(x1 > 20.0, "a charge into {target} at x1 digs {x1} px");
        for k in SCALES[1..].iter().copied() {
            let at = dug("charge", target, k, &settings);
            assert!((at - x1).abs() <= 0.02 * x1 + 1.0, "a charge into {target} at x{k}: {at} px against {x1}");
        }
    }
}
