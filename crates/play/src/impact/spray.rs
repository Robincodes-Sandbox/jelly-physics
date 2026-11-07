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
/// Speed scatter: each fragment's speed is the budget's mean times a lognormal draw of this sigma, renormalised so the
/// fragments carry exactly the kinetic energy given: most go slower than the mean and a few much faster. TASTE VALUE
/// standing in for Housen and Holsapple 2011 (Icarus 211, ejecta speed falls as a power of launch radius), which
/// spreads speeds over more than a decade.
const FRAG_SPEED_SIGMA: f32 = 0.7;
/// Standard deviation of a fragment's angle about the curtain, rad, and the share thrown anywhere within
/// [`WILD_RAD`] of the normal instead (rough rims, fragments striking each other). TASTE VALUES: Robin, 4 Nov, "a lot
/// more organic, messy".
const CURTAIN_SIGMA_RAD: f32 = 0.2;
const WILD_SHARE: f32 = 0.15;
const WILD_RAD: f32 = 1.3;
/// Wild throws keep at least this far off the normal, rad: none straight back up the round's path.
const WILD_MIN_RAD: f32 = 0.35;
/// Fastest a fragment goes against the budget's mean speed, times: the lognormal's tail clipped. TASTE VALUE.
const FRAG_SPEED_MAX_K: f32 = 2.5;
/// Of a square hit's fragment seeded off to one side of the crater's centre (more than [`SIDE_PX`] along the surface), the chance it
/// flies to that side of the curtain: a crater's rim throws outward from where it is.
const SIDE_PX: f32 = 0.75;
const SIDE_CHANCE: f32 = 0.75;
/// Below this sine of the incidence a hit counts as square for that, about 17 degrees.
const SQUARE_SIN: f32 = 0.3;
/// How far a fragment starts from the point between two seeds it is placed at, px either way.
const SEED_JITTER_PX: f32 = 0.7;

/// Share of the energy a round loses in dry grains (sand, gravel, soil) that leaves as the ejecta's kinetic energy.
/// Hartmann 1983, "Energy partitioning in impacts into regolith-like powders", Lunar Planet. Sci. XIV, 281-282, fig. 1
/// (Ames vertical gun, basalt and pumice powders in vacuo, 5 to 2321 m/s): "(ejecta energy)/(impact energy) fraction
/// mostly ranged from 10^-4 to 10^-2 for V_imp < 1500 m/s", rising to 0.01-0.3 above; the coarser basalt powder lies
/// higher than the finer pumice, its fit at about 1% for a rifle round's 900 m/s (0.6% measured at about 600 m/s).
/// Sand is coarser than either, so the top of that range. Was [`EJECT_SHARE`] (0.1%, the pumice powder's level), which
/// threw a rifle strike's drawn grains at a median 0.75 m/s, most rising under a pixel.
const GRAIN_EJECT_SHARE: f32 = 0.01;
/// Snow and powders (granular, density under [`LIGHT_KG_M3`]) are blown out from just under the surface with this
/// share of the energy they took, against [`GRAIN_EJECT_SHARE`] for the rest. TASTE BAND, deliberately exaggerated (Robin,
/// 4 Nov: "an outward blast from just under the surface"); now 0.2% as a GAME CHOICE; the earlier 40% made an unphysical fountain.
const LIGHT_BLAST_SHARE: f32 = 0.002;
const LIGHT_KG_M3: f32 = 800.0;
/// How far under the surface the light-matter blast starts, px.
const LIGHT_DEPTH_PX: f32 = 1.5;
/// Liquid droplets: this share of the energy a round loses in the liquid's first [`SHARE_RADIUS_LIQUID_PX`] goes into
/// drawn droplets thrown out at random about the normal. TASTE VALUE, visual only: the liquid's mass stays the pushes'.
const DROP_SHARE: f32 = 0.02;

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
    /// Cohesionless matter's ejecta scaling (`crate::ejecta`): the drawn pieces' median speed is at most the row's
    /// median times sqrt(g R) of the crater (`Budget::froude_m_s`), so they land in the same pixels at every world
    /// scale. `None` for ground, whose chips are the strength regime's and keep their speed in m/s.
    pub(super) regime: Option<crate::ejecta::Row>,
    /// Share lofted as fine dust into the air; dry loose beds hold a smaller reservoir of fines.
    pub(super) fines: f32,
}

/// The debris of matter of family `kind` and bulk `density`, kg/m³, at `wetness`, 0 dry to 1 saturated.
///
/// SEAM for per-particle wetness (#165, #153): every caller passes 0.0 today, which gives exactly the round-three
/// behaviour. Once a particle carries a wetness, pass the struck particle's here (the two calls in `impact.rs`'s
/// `sprays`, and `crater::carve` for ground): dry snow, light, puffs out from under the surface; wet snow's clods grow
/// and its blast falls to the ordinary eject share; past [`SLUSH_WETNESS`] it splashes as droplets like a liquid. The
/// fines share (step 3) falls with wetness: wet ground does not make dust.
pub(super) fn debris(kind: Kind, density: f32, wetness: f32) -> Debris {
    let w = wetness.clamp(0.0, 1.0);
    if kind == Kind::Liquid || (kind == Kind::Grains && w >= SLUSH_WETNESS) {
        return Debris {
            range: FRAG_DROPS_M,
            share: DROP_SHARE,
            below_px: 0.0,
            drops: true,
            cap_m_s: f32::INFINITY,
            regime: Some(crate::ejecta::WATER),
            fines: 0.0,
        };
    }
    if kind == Kind::Grains {
        let dry = if density < LIGHT_KG_M3 { LIGHT_BLAST_SHARE } else { GRAIN_EJECT_SHARE };
        let (lo, hi) = FRAG_GRAINS_M;
        let hi = (hi * (1.0 + (CLUMP_GROWTH - 1.0) * w)).min(FRAG_GROUND_M.1);
        return Debris {
            range: (lo, hi),
            share: dry + (EJECT_SHARE - dry) * w,
            below_px: LIGHT_DEPTH_PX,
            drops: false,
            cap_m_s: f32::INFINITY,
            regime: Some(crate::ejecta::SAND),
            fines: if density < LIGHT_KG_M3 { 0.0 } else { super::puff::LOOSE_FINES_SHARE * (1.0 - w) },
        };
    }
    Debris {
        range: FRAG_GROUND_M,
        share: EJECT_SHARE,
        below_px: 0.0,
        drops: false,
        cap_m_s: f32::INFINITY,
        regime: None,
        fines: super::puff::FINES_SHARE * (1.0 - w),
    }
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
    /// sqrt(g R) of the crater the spray comes from, m/s (`crate::ejecta::froude_m_s`); what a gravity-regime
    /// [`Debris`] speed is a multiple of.
    pub(super) froude_m_s: f32,
    /// Where the matter really came from, world px: the crater's cut pixels or the grains the round pushed. Each
    /// fragment starts between two of them, jittered; with none, at `at`.
    pub(super) seeds: Vec<(f32, f32)>,
}

/// Speed from impulse N s and fragment mass kg. Used before the common energy normalisation.
fn impulse_speed(impulse_ns: f32, mass_kg: f32) -> f32 {
    impulse_ns / mass_kg
}

/// A standard normal draw (Box and Muller).
fn normal(draws: &mut Draws) -> f32 {
    let (u, v) = (draws.unit().max(1e-7), draws.unit());
    (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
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
    // Near square, where neither side is downrange, a fragment flies to the side of the crater it came from.
    let square = tx.hypot(ty) < SQUARE_SIN;
    // The rotation that turns the normal towards downrange is positive when n x t is.
    let downrange_sign = if b.n.0 * ty - b.n.1 * tx >= 0.0 { 1.0 } else { -1.0 };
    let (ax, ay) = b.n;
    let start = events.len();
    let (mut drawn, mut sum_e) = (0.0f32, 0.0f32);
    let mut frags: Vec<(f32, f32, f32, f32)> = Vec::new();
    while frags.len() < FRAGS_MAX && drawn < b.mass_kg {
        let d = size(draws.unit(), range);
        let m = (b.density * std::f32::consts::PI / 6.0 * d * d * d).min(b.mass_kg - drawn);
        let below = b.debris.below_px * draws.unit();
        let (x, y) = if b.seeds.is_empty() {
            (b.at.0 - b.n.0 * below, b.at.1 - b.n.1 * below)
        } else {
            let n = b.seeds.len();
            let mut pick = || b.seeds[((draws.unit() * n as f32) as usize).min(n - 1)];
            let (p, q) = (pick(), pick());
            let t = draws.unit();
            let (jx, jy) = (SEED_JITTER_PX * (2.0 * draws.unit() - 1.0), SEED_JITTER_PX * (2.0 * draws.unit() - 1.0));
            (p.0 + (q.0 - p.0) * t + jx, p.1 + (q.1 - p.1) * t + jy)
        };
        let a = if b.debris.drops {
            (2.0 * draws.unit() - 1.0) * FRAG_SPREAD_RAD
        } else if draws.unit() < WILD_SHARE {
            let side = if draws.unit() < 0.5 { -1.0 } else { 1.0 };
            side * (WILD_MIN_RAD + (WILD_RAD - WILD_MIN_RAD) * draws.unit())
        } else {
            // Along the surface from the strike: positive is the side a positive turn of the normal faces.
            let o = (x - b.at.0) * -b.n.1 + (y - b.at.1) * b.n.0;
            let side = if square && o.abs() > SIDE_PX && draws.unit() < SIDE_CHANCE {
                o.signum()
            } else if draws.unit() < downrange_chance {
                downrange_sign
            } else {
                -downrange_sign
            };
            side * (CURTAIN_RAD + CURTAIN_SIGMA_RAD * normal(draws))
        };
        let z = normal(draws);
        let impulse_weight = (FRAG_SPEED_SIGMA * z - 0.5 * FRAG_SPEED_SIGMA * FRAG_SPEED_SIGMA).exp().min(FRAG_SPEED_MAX_K);
        // Each piece receives a sampled impulse, not a sampled speed: v = J/m.
        let min_mass = b.density * std::f32::consts::PI / 6.0 * range.0.powi(3);
        let k = impulse_speed(impulse_weight * min_mass, m);
        frags.push((d, m, a, k));
        sum_e += 0.5 * m * k * k;
        drawn += m;
        events.extend_from_slice(&[FRAG, x, y, ax * a.cos() - ay * a.sin(), ax * a.sin() + ay * a.cos(), 0.0]);
    }
    // Impulses: the drawn fragments are a sample of the budget, so each moves as its share of the whole would: the mean
    // speed is the budget's, sqrt(2 ke / M), and the impulses are reduced only if they would exceed that energy. Unused work stays dissipated. What the
    // cap leaves undrawn is the fines (step 3: the dust).
    let k2 = sum_e * 2.0 / drawn.max(1e-12);
    let mut v = (2.0 * b.ke_j / (b.mass_kg * k2.max(1.0))).sqrt();
    // Cohesionless matter: the drawn pieces' median at most the gravity regime's (Housen and Holsapple 2011), whatever
    // energy is left over stays dissipated. The median of the drawn impulse speeds sets the scale, so the drawn
    // fragments' own median is the row's, by number.
    if let Some(row) = b.debris.regime
        && !frags.is_empty()
    {
        let mut ks: Vec<f32> = frags.iter().map(|f| f.3).collect();
        ks.sort_by(f32::total_cmp);
        let mid = ks[ks.len() / 2].max(1e-12);
        let median = row.median() * b.froude_m_s / mid;
        v = v.min(median);
        // Droplets are drawn only (the liquid's mass stays the pushes'), so they take the median speed outright and
        // are fewer instead, the last drawn going until they carry no more than their energy.
        if b.debris.drops {
            v = median;
            while frags.len() > 1 && sum_e * v * v > b.ke_j {
                let (_, m, _, k) = frags.pop().unwrap_or_default();
                sum_e -= 0.5 * m * k * k;
                drawn -= m;
                events.truncate(start + 6 * frags.len());
            }
        }
    }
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

#[cfg(test)]
#[path = "spray_tests.rs"]
mod tests;
