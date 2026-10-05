//! Slip: a pixel moving through the mixture in its cell. The grid carries one velocity per cell, so two liquids mixed
//! finer than a cell would ride it together for ever; each pixel is a blob of its own material, one pixel across,
//! and settles or rises through the cell's mixture at its terminal speed. Newton drag, capped by Stokes drag where
//! the surroundings are viscous (lava, crude). Grains in liquid sink or float by the same law.
//!
//! The slip moves positions only. It never enters a particle's velocity, so it carries no momentum to the grid: the
//! potential energy it releases leaves the system, as drag would take it.

use crate::grid::{Mac, MATTER};
use jp_base::dmath::sqrt;
use jp_world::Particles;

/// Vertical slip per particle in m/s, up positive, into `out`. Zero outside matter cells and in a cell of one
/// density, exactly: the cell's mean density can differ from its particles' by rounding.
pub fn vertical(mac: &Mac, p: &Particles, g: f32, drag_coefficient: f32, out: &mut Vec<f32>) {
    out.clear();
    let d = mac.s;
    let vol = d * d * d;
    for k in 0..p.len() {
        let c = mac.cell_of(p.x_m[k], p.y_m[k]);
        out.push(match c {
            Some(c) if mac.cell[c] == MATTER && mac.mixed[c] => {
                terminal(p.mass_kg[k] / vol, mac.rho[c], mac.viscosity_pa_s[c], d, g, drag_coefficient)
            }
            _ => 0.0,
        });
    }
}

/// Terminal speed of a blob of density `rho_p` and size `d` in a fluid of density `rho_f` and viscosity `mu`; down
/// (negative) when the blob is the denser.
fn terminal(rho_p: f32, rho_f: f32, mu: f32, d: f32, g: f32, cd: f32) -> f32 {
    let dr = rho_p - rho_f;
    if dr == 0.0 {
        return 0.0;
    }
    let newton = sqrt(4.0 / 3.0 * g * d * dr.abs() / (cd * rho_f));
    let speed = if mu > 0.0 { newton.min(g * d * d * dr.abs() / (18.0 * mu)) } else { newton };
    if dr > 0.0 { -speed } else { speed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blob_sinks_or_rises_by_density_and_stalls_in_syrup() {
        // A 0.1 m blob of oil in water rises at about 0.7 m/s; brine in water sinks slower; nothing moves in its own
        // kind; lava in lava-weighted syrup is held to the Stokes speed.
        let up = terminal(830.0, 1000.0, 0.001, 0.1, 9.81, 0.44);
        assert!((0.65..0.75).contains(&up), "{up}");
        let down = terminal(1100.0, 1000.0, 0.001, 0.1, 9.81, 0.44);
        assert!(down < 0.0 && down > -up, "{down}");
        assert_eq!(terminal(1000.0, 1000.0, 0.001, 0.1, 9.81, 0.44), 0.0);
        let stokes = terminal(2700.0, 1000.0, 300.0, 0.1, 9.81, 0.44);
        assert!((stokes + 9.81 * 0.01 * 1700.0 / 5400.0).abs() < 1e-6, "{stokes}");
    }
}
