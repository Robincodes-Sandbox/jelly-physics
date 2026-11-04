//! The fragment spray (#166): the matter a round throws out of the slices the plane does not simulate, drawn and never
//! simulated. The plane's own debris stays the solver's, few and mass exact (`chip`, the pushes); what the 3D crater
//! takes outside the slab is reported here as many small fragments, their masses summing to that budget, so a hit
//! throws a spray as wide as the real crater's without a gram of the slice's matter leaving it twice.

use super::*;

/// Event kind of a drawn fragment: x, y in world pixels, vx, vy in m/s, then `material * 32 + d_mm`, its diameter in
/// whole millimetres (1 to 31) packed with its material.
pub const FRAG: f32 = 5.0;
/// Turcotte 1986 (J. Geophys. Res. 91(B2) 1921, "Fractals and fragmentation"): the number of fragments larger than r
/// goes as r^-D, D about 2.5 for rock broken by impact and blasting (his table 1, 1.9 to 2.9). Sizes are drawn from it.
const FRAG_D: f32 = 2.5;
/// Fragment diameters drawn, m: a crater's from 1 mm to the 15 mm of a pixel (above that it would be the solver's
/// debris); a granular material's from 0.5 to 3 mm, the size of its grains and clods.
const FRAG_GROUND_M: (f32, f32) = (0.001, 0.015);
const FRAG_GRAINS_M: (f32, f32) = (0.0005, 0.003);
/// Liquid droplets, m: half a millimetre to 4 mm, about the largest drop surface tension holds together in flight.
const FRAG_DROPS_M: (f32, f32) = (0.0005, 0.004);
/// Most fragments one strike draws; past this the budget's rest is not drawn and is reported (`Carved::undrawn_kg`).
pub const FRAGS_MAX: usize = 64;
/// Half angle of the spray about its axis, rad (wider than the solver's chips: the 3D crater's rim faces every way).
const FRAG_SPREAD_RAD: f32 = 1.0;
/// Speed spread: each fragment's speed is the budget's mean times a draw in [1 - S, 1 + S], renormalised so the
/// fragments carry exactly the kinetic energy given.
const FRAG_SPEED_SPREAD: f32 = 0.6;
/// Snow and powders (granular, density under [`LIGHT_KG_M3`]) are blown out from just under the surface with this
/// share of the energy they took, against [`EJECT_SHARE`] for the rest. TASTE BAND, deliberately exaggerated (Robin,
/// 4 Nov: "an outward blast from just under the surface"); 0.3 to 0.5 reads as a puff, not a fountain.
pub(super) const LIGHT_BLAST_SHARE: f32 = 0.4;
pub(super) const LIGHT_KG_M3: f32 = 800.0;
/// How far under the surface the light-matter blast starts, px.
const LIGHT_DEPTH_PX: f32 = 1.5;
/// Liquid droplets: this share of the energy a round loses in the liquid's first [`SHARE_RADIUS_LIQUID_PX`] goes into
/// drawn droplets thrown out at random about the normal. TASTE VALUE, visual only: the liquid's mass stays the pushes'.
pub(super) const DROP_SHARE: f32 = 0.02;
/// Fastest a drawn droplet leaves, m/s (a lava fleck rises about 1.3 m).
pub(super) const DROP_MAX_M_S: f32 = 5.0;

/// What a spray is drawn from: where, the surface normal and the round's direction there, the mass budget and the
/// kinetic energy it carries, the material's density and id, and its size range.
pub(super) struct Budget {
    pub(super) at: (f32, f32),
    pub(super) n: (f32, f32),
    pub(super) d: (f32, f32),
    pub(super) mass_kg: f32,
    pub(super) ke_j: f32,
    pub(super) density: f32,
    pub(super) material: u16,
    pub(super) kind: Kind,
}

/// A diameter from the truncated power law N(>r) ∝ r^-D on (lo, hi), by inverting its distribution at `u`.
fn size(u: f32, (lo, hi): (f32, f32)) -> f32 {
    let q = (lo / hi).powf(FRAG_D);
    lo * (1.0 - u * (1.0 - q)).powf(-1.0 / FRAG_D)
}

/// Draws the spray into `events` as [`FRAG`] events and returns the mass drawn, kg: sizes by number from the power law,
/// so the drawn fragments are a sample of the budget and the rest of its mass is the fines. Bounded by [`FRAGS_MAX`].
pub(super) fn spray(events: &mut Vec<f32>, draws: &mut Draws, b: &Budget) -> f32 {
    if b.mass_kg <= 0.0 || b.ke_j <= 0.0 || b.density <= 0.0 {
        return 0.0;
    }
    let range = match b.kind {
        Kind::Grains => FRAG_GRAINS_M,
        Kind::Liquid => FRAG_DROPS_M,
        _ => FRAG_GROUND_M,
    };
    let dot = b.d.0 * b.n.0 + b.d.1 * b.n.1;
    let (rx, ry) = (b.d.0 - 2.0 * dot * b.n.0, b.d.1 - 2.0 * dot * b.n.1);
    // Liquid is thrown about the normal; broken matter between the normal and the round's reflection.
    let reflect = if b.kind == Kind::Liquid { 0.0 } else { EJECT_REFLECT };
    let (ax, ay) = (b.n.0 + reflect * rx, b.n.1 + reflect * ry);
    let al = ax.hypot(ay).max(1e-6);
    let (ax, ay) = (ax / al, ay / al);
    let start = events.len();
    let (mut drawn, mut sum_e) = (0.0f32, 0.0f32);
    let mut frags: Vec<(f32, f32, f32, f32)> = Vec::new();
    while frags.len() < FRAGS_MAX && drawn < b.mass_kg {
        let d = size(draws.unit(), range);
        let m = (b.density * std::f32::consts::PI / 6.0 * d * d * d).min(b.mass_kg - drawn);
        let a = (draws.unit() - 0.5) * 2.0 * FRAG_SPREAD_RAD;
        let k = 1.0 + FRAG_SPEED_SPREAD * (2.0 * draws.unit() - 1.0);
        let below = if b.kind == Kind::Grains { LIGHT_DEPTH_PX * draws.unit() } else { 0.0 };
        frags.push((d, m, a, k));
        sum_e += 0.5 * m * k * k;
        drawn += m;
        let (x, y) = (b.at.0 - b.n.0 * below, b.at.1 - b.n.1 * below);
        events.extend_from_slice(&[FRAG, x, y, ax * a.cos() - ay * a.sin(), ax * a.sin() + ay * a.cos(), 0.0]);
    }
    // Speeds: the drawn fragments are a sample of the budget, so each moves as its share of the whole would: the mean
    // speed is the budget's, sqrt(2 ke / M), and the draws' spread keeps the mass-weighted mean of k² at one. What the
    // cap leaves undrawn is the fines (step 3: the dust).
    let k2 = sum_e * 2.0 / drawn.max(1e-12);
    let v = (2.0 * b.ke_j / (b.mass_kg * k2.max(1e-6))).sqrt();
    let cap = if b.kind == Kind::Liquid { DROP_MAX_M_S } else { f32::INFINITY };
    for (i, &(d, _, _, k)) in frags.iter().enumerate() {
        let e = &mut events[start + 6 * i..start + 6 * i + 6];
        let sp = (v * k).min(cap);
        e[3] *= sp;
        e[4] *= sp;
        e[5] = f32::from(b.material) * 32.0 + (d * 1000.0).round().clamp(1.0, 31.0);
    }
    drawn
}
