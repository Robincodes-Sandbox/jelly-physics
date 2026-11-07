//! Contact losses shared by resolved masks and sub-grid rounds. Geometry is supplied by the caller.
use super::*;

/// Existing liquid correlation's minimum Reynolds number; below it the exchange uses the analytic Stokes limit.
pub(super) const RE_FLOOR: f32 = 1e-3;

pub struct LiquidContact {
    pub speed_m_s: f32,
    pub distance_m: f32,
    pub mass_kg: f32,
    pub diameter_m: f32,
    pub area_m2: f32,
    pub density_kg_m3: f32,
    pub viscosity_pa_s: f32,
    pub tumbling: bool,
    pub near_surface: bool,
}

pub struct Exchange {
    pub speed_m_s: f32,
    pub lost_j: f32,
    pub momentum_n_s: f32,
    pub crown_share: f32,
}

/// Schiller–Naumann drag, Poncelet integration and the same entry-crown law for every projectile class.
/// A resolved mask supplies its actual projected area; sub-grid rounds may supply their registered tumble model.
pub fn liquid_exchange(c: LiquidContact) -> Exchange {
    let cd = if c.tumbling { CD_TUMBLE } else { liquid_cd(c.speed_m_s, c.diameter_m, c.density_kg_m3, c.viscosity_pa_s) };
    let area = c.area_m2 * if c.tumbling { TUMBLE_AREA } else { 1.0 };
    // Below the existing correlation's Re floor, use its analytic Stokes limit instead of losing mu dependence.
    // The sphere's 3 pi mu d damping is scaled by the supplied projected area; dt = travelled distance / speed.
    let re = c.density_kg_m3 * c.speed_m_s * c.diameter_m / c.viscosity_pa_s;
    let next = if re < RE_FLOOR && c.speed_m_s > 0.0 {
        let lambda = 12.0 * c.viscosity_pa_s * area / (c.mass_kg * c.diameter_m);
        c.speed_m_s * (-lambda * c.distance_m / c.speed_m_s).exp()
    } else {
        poncelet_speed(c.speed_m_s, c.distance_m, c.mass_kg, area, c.density_kg_m3, 0.0, cd)
    };
    Exchange {
        speed_m_s: next,
        lost_j: 0.5 * c.mass_kg * (c.speed_m_s * c.speed_m_s - next * next),
        momentum_n_s: c.mass_kg * (c.speed_m_s - next),
        crown_share: crown_share(c.near_surface, c.speed_m_s, c.diameter_m, c.density_kg_m3, c.viscosity_pa_s),
    }
}
