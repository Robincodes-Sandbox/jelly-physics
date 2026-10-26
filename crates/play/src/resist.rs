//! The force law (ADR 0066): what a material pushes back on a projectile's nose with, how the nose flows, and the two
//! breaking criteria. Pure functions of a material's columns and a state; no engine types.

use crate::Props;

/// The stress on the nose at speed `v` in a material, Pa: `R_t + B v + C rho v^2 / 2` (Poncelet; Forrestal; Moxnes).
pub fn stress(p: &Props, v: f32) -> f32 {
    p.resist_pa + p.resist_linear_pa_s_m * v + 0.5 * p.resist_drag * p.density_kg_m3 * v * v
}

/// The stress on a nose going into loose grains before it is a diameter in: the inertial term only. Grains' strength
/// is friction under the pressure of what lies over them, nothing at a free surface (Katsuragi and Durian 2007, Nature
/// Physics 3:420, measure it growing with depth from zero); `R_t` and `B` are fitted to bulk penetration. Ricochet
/// off sand then follows Soliman, Reid and Johnson's inertial law, as off water it follows Johnson and Reid's.
/// Liquids have no strength terms; solids keep theirs at the surface.
pub fn surface_stress(p: &Props, v: f32) -> f32 {
    0.5 * p.resist_drag * p.density_kg_m3 * v * v
}

/// The presented area after `ds` of travel at nose stress `sigma`: past the projectile's strength `yp` the nose flows
/// and its area grows towards `a0 cap` over one `length` (Tate and Alekseevskii's flow criterion; the cap stands for
/// mushroom and yaw together).
pub fn grow_area(a: f32, a0: f32, cap: f32, ds: f32, length: f32, sigma: f32, yp: f32) -> f32 {
    if sigma <= yp || length <= 0.0 {
        return a;
    }
    let target = a0 * cap;
    if a >= target { a } else { a + (target - a) * (ds / length).min(1.0) }
}

/// The rate `v^2` changes at with distance in bulk, `d(v^2)/ds = -2 F / m`, at `u = v^2`, for area `a` and mass `m`.
fn dudx(p: &Props, a: f32, m: f32, u: f32) -> f32 {
    -2.0 * a * stress(p, u.max(0.0).sqrt()) / m
}

/// One bulk step: the speed after `ds` along the path from `v`, and the distance actually gone, which is less than
/// `ds` where the projectile stops inside it. Second order (midpoint) in `v^2`, so a step of a pixel and steps of a
/// millimetre agree.
pub fn bulk_step(p: &Props, a: f32, m: f32, v: f32, ds: f32) -> (f32, f32) {
    let u0 = v * v;
    let k1 = dudx(p, a, m, u0);
    let um = u0 + 0.5 * ds * k1;
    if um <= 0.0 {
        // Stops before the midpoint: the first-order distance to rest, at the starting rate.
        return (0.0, (u0 / -k1).min(ds));
    }
    let k2 = dudx(p, a, m, um);
    let u1 = u0 + ds * k2;
    if u1 <= 0.0 {
        return (0.0, (u0 / -k2).min(ds));
    }
    (u1.sqrt(), ds)
}

/// The radius about the path inside which a brittle material is crushed, m: the stress falls from `sigma` at the nose
/// of radius `a` as `(a / r)^2` and crushes where it still exceeds the material's `compressive_strength_pa`. Zero when
/// the material is not brittle or the nose stress does not crush it.
pub fn crushed_radius(p: &Props, a: f32, sigma: f32) -> f32 {
    if p.compressive_strength_pa <= 0.0 || sigma <= p.compressive_strength_pa {
        return 0.0;
    }
    a * (sigma / p.compressive_strength_pa).sqrt()
}

/// The share of a pixel of side `s` whose centre is `d` from the path that lies inside the crushed radius `rc`,
/// across the path; the pixel is one pixel thick, so the crushed cylinder's share of that slice is `min(1, 2 rc / s)`.
pub fn crushed_share(d: f32, rc: f32, s: f32) -> f32 {
    if rc <= 0.0 {
        return 0.0;
    }
    let lo = (d - 0.5 * s).max(-rc);
    let hi = (d + 0.5 * s).min(rc);
    ((hi - lo).max(0.0) / s) * (2.0 * rc / s).min(1.0)
}

/// Damage a ductile pixel of side `s` gains from `de` joules spent in it: the work over its toughness times its
/// volume. Zero for a material with no toughness.
pub fn work_damage(p: &Props, de: f32, s: f32) -> f32 {
    if p.toughness_j_m3 <= 0.0 { 0.0 } else { de / (p.toughness_j_m3 * s * s * s) }
}

/// The fastest speed the solver may be handed a pixel at (ADR 0066): `substeps x cfl x cell_m x tick_hz`, the matter
/// crossing at most `cfl` cells a substep in the substeps the frame affords.
pub fn v_solver(substeps: f32, cfl: f32, cell_m: f32, tick_hz: f32) -> f32 {
    substeps * cfl * cell_m * tick_hz
}

/// Air's density at sea level, kg/m3: the ISA standard atmosphere (ISO 2533).
pub const AIR_DENSITY_KG_M3: f32 = 1.225;

/// The speed after `dt` of quadratic air drag from `v`: `dv/dt = -k v^2` with `k = rho cd A / 2m`, exactly.
pub fn air_drag(v: f32, cd: f32, area: f32, m: f32, dt: f32) -> f32 {
    let k = 0.5 * AIR_DENSITY_KG_M3 * cd * area / m;
    v / (1.0 + k * v * dt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sand() -> Props {
        Props { density_kg_m3: 1600.0, resist_pa: 1.0e6, resist_linear_pa_s_m: 6.47e5, resist_drag: 0.65, ..Props::default() }
    }

    #[test]
    fn a_step_is_second_order() {
        // Water, no strength: v falls as exp(-s / L), L = 2m / (C rho A).
        let water = Props { density_kg_m3: 1000.0, resist_drag: 0.3, ..Props::default() };
        let (m, a) = (0.004, 2.55e-5);
        let l = 2.0 * m / (0.3 * 1000.0 * a);
        let (mut v, mut x) = (900.0f32, 0.0f32);
        while x < l {
            v = bulk_step(&water, a, m, v, 0.0075).0;
            x += 0.0075;
        }
        assert!((v / 900.0 - (-x / l).exp()).abs() < 2e-3, "{v}");
    }

    #[test]
    fn a_stop_spends_the_step() {
        let (v, gone) = bulk_step(&sand(), 2.55e-5, 0.004, 3.0, 0.01);
        assert!(v == 0.0 && gone > 0.0 && gone < 0.01);
    }

    #[test]
    fn the_crushed_radius_is_two_centimetres_for_a_rifle_in_concrete() {
        let concrete = Props { density_kg_m3: 2400.0, resist_pa: 3.9e8, resist_drag: 1.0, compressive_strength_pa: 3.0e7, ..Props::default() };
        let s = stress(&concrete, 940.0);
        assert!((s / 1.45e9 - 1.0).abs() < 0.05, "{s}");
        let rc = crushed_radius(&concrete, 0.00285, s);
        assert!((0.018..0.022).contains(&rc), "{rc}");
    }
}
