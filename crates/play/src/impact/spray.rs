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
/// Half angle of a droplet spray about its axis, rad.
const FRAG_SPREAD_RAD: f32 = 1.0;
/// Broken matter leaves a crater as a hollow cone, the ejecta curtain, at about 45 degrees to the surface (Melosh 1989,
/// Impact Cratering, ch. 6), not back along the round's path: in the plane, either side of the axis at this angle.
const CURTAIN_RAD: f32 = std::f32::consts::FRAC_PI_4;
/// Scatter of a fragment about the curtain, either way, rad. TASTE VALUE: rough rims and irregular fragments.
const CURTAIN_SCATTER_RAD: f32 = 0.3;
/// Speed spread: each fragment's speed is the budget's mean times a draw in [1 - S, 1 + S], renormalised so the
/// fragments carry exactly the kinetic energy given.
const FRAG_SPEED_SPREAD: f32 = 0.6;
/// Snow and powders (granular, density under [`LIGHT_KG_M3`]) are blown out from just under the surface with this
/// share of the energy they took, against [`EJECT_SHARE`] for the rest. TASTE BAND, deliberately exaggerated (Robin,
/// 4 Nov: "an outward blast from just under the surface"); 0.3 to 0.5 reads as a puff, not a fountain.
const LIGHT_BLAST_SHARE: f32 = 0.4;
const LIGHT_KG_M3: f32 = 800.0;
/// How far under the surface the light-matter blast starts, px.
const LIGHT_DEPTH_PX: f32 = 1.5;
/// Liquid droplets: this share of the energy a round loses in the liquid's first [`SHARE_RADIUS_LIQUID_PX`] goes into
/// drawn droplets thrown out at random about the normal. TASTE VALUE, visual only: the liquid's mass stays the pushes'.
const DROP_SHARE: f32 = 0.02;
/// Fastest a drawn droplet leaves, m/s (a lava fleck rises about 1.3 m).
pub(super) const DROP_MAX_M_S: f32 = 5.0;

/// Wetness from which loose matter flies as droplets rather than clods (slush), 0 dry to 1 saturated. TASTE VALUE,
/// unused until a wetness is passed to [`debris`].
const SLUSH_WETNESS: f32 = 0.7;
/// How much a fully wet clod's largest size grows over a dry grain's, times: wet snow throws clumps. TASTE VALUE.
const CLUMP_GROWTH: f32 = 4.0;

/// How a material's broken matter flies, from its properties alone and never from its name (Robin, 4 Nov): the size
/// range drawn, the share of the energy it is thrown with, how far under the surface it starts, whether it is thrown
/// about the normal as droplets, and the fastest it leaves.
#[derive(Clone, Copy)]
pub(super) struct Debris {
    pub(super) range: (f32, f32),
    pub(super) share: f32,
    pub(super) below_px: f32,
    pub(super) drops: bool,
    pub(super) cap_m_s: f32,
}

/// The debris of matter of family `kind` and bulk `density`, kg/m³, at `wetness`, 0 dry to 1 saturated.
///
/// SEAM for per-particle wetness (#165, #153): every caller passes 0.0 today, which gives exactly the round-three
/// behaviour. Once a particle carries a wetness, pass the struck particle's here (the two calls in `impact.rs`'s
/// `sprays`, and `crater::carve` for ground): dry snow, light, puffs out from under the surface; wet snow's clods grow
/// and its blast falls to the ordinary eject share; past [`SLUSH_WETNESS`] it splashes as droplets like a liquid. The
/// dust share of step 3 belongs here too, falling with wetness.
pub(super) fn debris(kind: Kind, density: f32, wetness: f32) -> Debris {
    let w = wetness.clamp(0.0, 1.0);
    if kind == Kind::Liquid || (kind == Kind::Grains && w >= SLUSH_WETNESS) {
        return Debris { range: FRAG_DROPS_M, share: DROP_SHARE, below_px: 0.0, drops: true, cap_m_s: DROP_MAX_M_S };
    }
    if kind == Kind::Grains {
        let dry = if density < LIGHT_KG_M3 { LIGHT_BLAST_SHARE } else { EJECT_SHARE };
        let (lo, hi) = FRAG_GRAINS_M;
        let hi = (hi * (1.0 + (CLUMP_GROWTH - 1.0) * w)).min(FRAG_GROUND_M.1);
        return Debris { range: (lo, hi), share: dry + (EJECT_SHARE - dry) * w, below_px: LIGHT_DEPTH_PX, drops: false, cap_m_s: f32::INFINITY };
    }
    Debris { range: FRAG_GROUND_M, share: EJECT_SHARE, below_px: 0.0, drops: false, cap_m_s: f32::INFINITY }
}

/// What a spray is drawn from: where, the surface normal and the round's direction there, the mass budget and the
/// kinetic energy it carries, the material's density and id, and how its debris flies.
pub(super) struct Budget {
    pub(super) at: (f32, f32),
    pub(super) n: (f32, f32),
    pub(super) d: (f32, f32),
    pub(super) mass_kg: f32,
    pub(super) ke_j: f32,
    pub(super) density: f32,
    pub(super) material: u16,
    pub(super) debris: Debris,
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
    let range = b.debris.range;
    let dot = b.d.0 * b.n.0 + b.d.1 * b.n.1;
    // About the surface normal. An oblique round throws more of the curtain downrange, the side its path runs along the
    // surface: that side is drawn with chance 1/2 + sin(incidence)/2 (Gault and Wedekind 1978, Proc. Lunar Planet. Sci.
    // 9, the ejecta grow lopsided downrange as the impact gets more oblique; the linear form is a TASTE VALUE).
    let (tx, ty) = (b.d.0 - dot * b.n.0, b.d.1 - dot * b.n.1);
    let downrange_chance = 0.5 + 0.5 * tx.hypot(ty).min(1.0);
    // The rotation that turns the normal towards downrange is positive when n x t is.
    let downrange_sign = if b.n.0 * ty - b.n.1 * tx >= 0.0 { 1.0 } else { -1.0 };
    let (ax, ay) = b.n;
    let start = events.len();
    let (mut drawn, mut sum_e) = (0.0f32, 0.0f32);
    let mut frags: Vec<(f32, f32, f32, f32)> = Vec::new();
    while frags.len() < FRAGS_MAX && drawn < b.mass_kg {
        let d = size(draws.unit(), range);
        let m = (b.density * std::f32::consts::PI / 6.0 * d * d * d).min(b.mass_kg - drawn);
        let u = draws.unit() - 0.5;
        let a = if b.debris.drops {
            2.0 * u * FRAG_SPREAD_RAD
        } else {
            let side = if draws.unit() < downrange_chance { downrange_sign } else { -downrange_sign };
            side * (CURTAIN_RAD + 2.0 * u * CURTAIN_SCATTER_RAD)
        };
        let k = 1.0 + FRAG_SPEED_SPREAD * (2.0 * draws.unit() - 1.0);
        let below = b.debris.below_px * draws.unit();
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
    let cap = b.debris.cap_m_s;
    for (i, &(d, _, _, k)) in frags.iter().enumerate() {
        let e = &mut events[start + 6 * i..start + 6 * i + 6];
        let sp = (v * k).min(cap);
        e[3] *= sp;
        e[4] *= sp;
        e[5] = f32::from(b.material) * 32.0 + (d * 1000.0).round().clamp(1.0, 31.0);
    }
    drawn
}
