//! Restitution, Coulomb friction and lubrication on a resolved coating. No material-name decisions.
use super::*;

/// Resolved film samples along a wall normal, one pixel apart; excess depth is a counted refusal.
pub const FILM_CELLS_MAX: u32 = 32;
/// MODEL CHOICE: Joseph et al., JFM 433 (2001), doi:10.1017/S0022112001003470 observe no rebound below St ~10.
/// `e_dry (1 - St_c/St)` is our interpolation, not a universal measured law for every shape or coating.
pub const CRITICAL_STOKES: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct Coating {
    pub material: u16,
    pub depth_m: f32,
    pub viscosity_pa_s: f32,
}

pub struct CoatingRead {
    pub coating: Option<Coating>,
    pub exhausted: bool,
}

/// Liquid cells between the solid face and clear space. Only resolved films; sub-pixel films belong to #170.
pub fn coating(m: &impl Matter, at: [f32; 2], normal: [f32; 2]) -> CoatingRead {
    let mut film: Option<Coating> = None;
    for step in 1..=FILM_CELLS_MAX {
        let q = [at[0] + normal[0] * step as f32, at[1] + normal[1] * step as f32];
        let c = cell(m, q[0].floor() as i32, q[1].floor() as i32);
        if c.kind != Kind::Liquid || film.is_some_and(|f| f.material != c.material) {
            return CoatingRead { coating: film, exhausted: false };
        }
        let Some(props) = m.props(c.material) else { return CoatingRead { coating: None, exhausted: false } };
        let f = film.get_or_insert(Coating { material: c.material, depth_m: 0.0, viscosity_pa_s: props.viscosity_pa_s });
        f.depth_m += m.pixel_m();
    }
    CoatingRead { coating: None, exhausted: true }
}

pub fn wet_stokes(mass_kg: f32, closing_m_s: f32, radius_m: f32, viscosity_pa_s: f32) -> f32 {
    mass_kg * closing_m_s / (6.0 * std::f32::consts::PI * viscosity_pa_s * radius_m * radius_m)
}

pub struct SurfaceContact {
    pub v: [f32; 2],
    pub normal: [f32; 2],
    pub mass_kg: f32,
    pub diameter_m: f32,
    pub restitution: f32,
    pub friction_mu: f32,
    pub coating: Option<Coating>,
}

pub struct SurfaceExchange {
    pub velocity_m_s: [f32; 2],
    pub captured: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SurfaceCapture {
    pub at_px: [f32; 2],
    pub normal: [f32; 2],
}

pub fn surface_exchange(c: SurfaceContact) -> SurfaceExchange {
    let dot = c.v[0] * c.normal[0] + c.v[1] * c.normal[1];
    if dot >= 0.0 {
        return SurfaceExchange { velocity_m_s: c.v, captured: false };
    }
    let stokes = c.coating.map(|f| wet_stokes(c.mass_kg, -dot, c.diameter_m * 0.5, f.viscosity_pa_s));
    let restitution = stokes.map_or(c.restitution, |st| c.restitution * (1.0 - CRITICAL_STOKES / st).max(0.0));
    let captured = stokes.is_some_and(|st| st <= CRITICAL_STOKES);
    let tangent = [-c.normal[1], c.normal[0]];
    let jn = -(1.0 + restitution) * c.mass_kg * dot;
    let jt = (-c.mass_kg * (c.v[0] * tangent[0] + c.v[1] * tangent[1])).clamp(-c.friction_mu * jn, c.friction_mu * jn);
    SurfaceExchange {
        velocity_m_s: [c.v[0] + (jn * c.normal[0] + jt * tangent[0]) / c.mass_kg, c.v[1] + (jn * c.normal[1] + jt * tangent[1]) / c.mass_kg],
        captured,
    }
}
