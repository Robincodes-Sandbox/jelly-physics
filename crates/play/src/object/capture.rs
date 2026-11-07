//! Discrete viscous contact until the continuum body evaluator can carry viscous stress (#209).
use super::*;
use crate::impact::{SurfaceCapture, coating};

#[derive(Clone, Debug, Default)]
pub struct ContactState {
    pub wet: crate::impact::Wet,
    pub film: Option<SurfaceCapture>,
    pub shear_loss_j: f64,
    pub wall_impulse_n_s: [f64; 2],
    pub wall_spin_impulse_kg_m2_s: f64,
    pub film_exhausted: u32,
}

/// A captured wall point is stored relative to COM. The coating is re-read every step, never a permanent stick flag.
pub fn retain(m: &impl Matter, n: &mut Nade, p: &mut Projectile, gun: &Gun, dt: f32) {
    let Some(mut film) = p.contact.film.take() else { return };
    film.at_px = [film.at_px[0] + n.x, film.at_px[1] + n.y];
    if crate::cell(m, film.at_px[0].floor() as i32, film.at_px[1].floor() as i32).kind != crate::Kind::Ground {
        return;
    }
    let read = coating(m, film.at_px, film.normal);
    p.contact.film_exhausted += u32::from(read.exhausted);
    let Some(coating) = read.coating else { return };
    // MODEL CHOICE: a Newtonian resolved film shears over projected area, k = mu A / h. The same k r² damps pitch.
    // Exact exponential damping is stable for tar without a larger substep count; dissipation remains accounted.
    let tangent = [-film.normal[1], film.normal[0]];
    let vt = n.v[0] * tangent[0] + n.v[1] * tangent[1];
    let area = contact::area_m2(p, gun, tangent);
    let k = f64::from(coating.viscosity_pa_s * area / coating.depth_m);
    let decay = (-k * f64::from(dt) / p.mass.mass_kg).exp() as f32;
    let r = f64::from(gun.diameter_mm * 1e-3 * 0.5);
    let spin = p.spin_rad_s;
    p.spin_rad_s *= (-k * r * r * f64::from(dt) / p.mass.inertia_kg_m2).exp() as f32;
    n.v[0] += tangent[0] * vt * (decay - 1.0);
    n.v[1] += tangent[1] * vt * (decay - 1.0);
    // Quasi-steady film transmits the reaction to its fixed wall; it is not another finite-mass owner.
    for (i, &t) in tangent.iter().enumerate() {
        p.contact.wall_impulse_n_s[i] += p.mass.mass_kg * f64::from(t * vt * (1.0 - decay));
    }
    p.contact.wall_spin_impulse_kg_m2_s += p.mass.inertia_kg_m2 * f64::from(spin - p.spin_rad_s);
    p.contact.shear_loss_j +=
        0.5 * p.mass.mass_kg * f64::from(vt * vt * (1.0 - decay * decay)) + 0.5 * p.mass.inertia_kg_m2 * f64::from(spin * spin - p.spin_rad_s * p.spin_rad_s);
    film.at_px = [film.at_px[0] - n.x, film.at_px[1] - n.y];
    p.contact.film = Some(film);
}
