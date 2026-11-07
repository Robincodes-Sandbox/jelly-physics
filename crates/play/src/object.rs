//! Material-mask projectiles and their sole motion owner (ADR 0096).
use crate::{Gun, Matter, Nade};
use jp_bodies::{Mask, MassProps, Pose};
use serde::Deserialize;

mod capture;
pub mod contact;
pub mod fuel;
pub mod step;

/// Fixed capacities, independent of the matter solver's guards.
pub const OBJECTS_MAX: usize = 64;
pub const MASK_CELLS_MAX: usize = 4096;
/// Existing grenade sweep ceiling; half-pixel translation plus rim travel per segment.
pub const SWEEP_STEPS_MAX: usize = 1024;
/// Game geometry: rounded ogive occupies the forward quarter of a cylindrical flying projectile.
const OGIVE_SHARE: f32 = 0.25;
/// Forward mass bias, a geometry choice until a section drawing supplies the casing/filler distribution.
const NOSE_WEIGHT: f64 = 0.5;
/// Initial object temperature, K (20 C).
pub const INITIAL_K: f32 = 293.15;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Fuze {
    Superquick,
    Delay,
    TimedContact,
    TimedLaunch,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub mass_units: u64,
    pub length_m: f32,
    pub charge_x_share: f32,
    pub fuze: Fuze,
    pub arming_m: f32,
    pub delay_s: f32,
    pub self_destruct_s: f32,
    pub cookoff_k: f32,
    pub casing_share: f32,
    pub casing_cp_j_kg_k: f32,
    pub filler_cp_j_kg_k: f32,
    pub conductivity_w_m_k: f32,
    pub source: String,
}

impl Row {
    pub fn valid(&self) -> bool {
        [
            self.length_m,
            self.charge_x_share,
            self.arming_m,
            self.delay_s,
            self.self_destruct_s,
            self.cookoff_k,
            self.casing_share,
            self.casing_cp_j_kg_k,
            self.filler_cp_j_kg_k,
            self.conductivity_w_m_k,
        ]
        .iter()
        .all(|x| x.is_finite() && *x >= 0.0)
            && self.mass_units > 0
            && self.charge_x_share <= 1.0
            && self.length_m > 0.0
            && self.self_destruct_s > 0.0
            && self.casing_share > 0.0
            && self.casing_share < 1.0
            && self.casing_cp_j_kg_k > 0.0
            && self.filler_cp_j_kg_k > 0.0
    }
}

#[derive(Clone, Debug)]
pub enum Motion {
    Flight(Mask),
    Coupled(u32),
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub fuel: Option<fuel::Fuel>,
    pub motion: Motion,
    pub mass: MassProps,
    pub angle_rad: f32,
    pub spin_rad_s: f32,
    pub travelled_m: f32,
    pub contacted: bool,
    pub contact_s: f32,
    pub contact: capture::ContactState,
    pub surface_burst_px: Option<[f32; 2]>,
    pub thermal: ThermalState,
    pub sweep_exhausted: u32,
    pub handovers: u32,
    pub initial_units: u64,
    pub remaining_units: u64,
    /// Where the centre of pressure sits in the mask's frame, m along its axis from the tail (`aero` rows only).
    pub cp_x_m: f32,
    /// This round's thrust-axis error, rad, drawn at launch (`aero` rows only).
    pub thrust_error_rad: f32,
    /// This round's swing of its thrust line about that error, drawn at launch (`aero` rows with a wobble only).
    pub wobble: crate::aero::Wobble,
}

#[derive(Clone, Debug)]
pub struct ThermalState {
    pub casing_k: f32,
    pub filler_k: f32,
    pub heat_j: f64,
    pub wait_s: f32,
    pub wind_m_s: [f32; 2],
}
impl Default for ThermalState {
    fn default() -> Self {
        Self { casing_k: INITIAL_K, filler_k: INITIAL_K, heat_j: 0.0, wait_s: 0.0, wind_m_s: [0.0; 2] }
    }
}

/// Version 1 object telemetry, sampled after physics and before retirement/detonation.
#[derive(Clone, Debug)]
pub struct Sample {
    pub id: u64,
    pub at_px: [f32; 2],
    pub velocity_m_s: [f32; 2],
    pub angle_rad: f32,
    pub spin_rad_s: f32,
    pub mass_units: u64,
    pub coupled: bool,
    pub age_s: f32,
    pub contact_s: f32,
    pub fuse_s: f32,
    pub filler_k: f32,
    pub captured: bool,
    pub shear_loss_j: f64,
    pub film_exhausted: u32,
    pub sweep_exhausted: u32,
    pub handovers: u32,
    pub terminal: bool,
}

impl Sample {
    pub fn of(n: &Nade, p: &Projectile, terminal: bool) -> Self {
        Self {
            id: n.id,
            at_px: [n.x, n.y],
            velocity_m_s: n.v,
            angle_rad: p.angle_rad,
            spin_rad_s: p.spin_rad_s,
            mass_units: p.remaining_units,
            coupled: matches!(p.motion, Motion::Coupled(_)),
            age_s: n.age_s,
            contact_s: p.contact_s,
            fuse_s: n.fuse_s,
            filler_k: p.thermal.filler_k,
            captured: p.contact.film.is_some(),
            shear_loss_j: p.contact.shear_loss_j,
            film_exhausted: p.contact.film_exhausted,
            sweep_exhausted: p.sweep_exhausted,
            handovers: p.handovers,
            terminal,
        }
    }
}

impl Projectile {
    pub fn new(m: &impl Matter, gun: &Gun, angle_rad: f32) -> Result<Self, String> {
        let row = gun.object.as_ref().ok_or("fused gun has no object row")?;
        let s = m.pixel_m();
        let (w, h) = ((row.length_m / s).ceil() as i32, (gun.diameter_mm * 1e-3 / s).ceil() as i32);
        if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > MASK_CELLS_MAX as i64 {
            return Err("projectile mask exceeds capacity".into());
        }
        let steel = m.table().id("steel").ok_or("object casing material missing")?;
        let mut mask = Mask::filled(w, h, steel, |x, y| (x + y * w) as u8);
        let mut weights = vec![0.0; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let radial = ((y as f32 + 0.5) / h as f32 * 2.0 - 1.0).abs();
                let nose = ((u - (1.0 - OGIVE_SHARE)) / OGIVE_SHARE).max(0.0);
                let i = (y * w + x) as usize;
                if radial * radial + nose * nose > 1.0 {
                    mask.material[i] = 0;
                } else {
                    weights[i] = 1.0 + NOSE_WEIGHT * f64::from(u);
                }
            }
        }
        let initial_units = row.mass_units;
        mask.represent(initial_units, &weights)?;
        let mass = mask.mass(m.table(), f64::from(s));
        let fuel = if let Some(motor) = &gun.motor {
            let cells: Vec<_> =
                mask.material.iter().enumerate().filter(|(i, mat)| **mat != 0 && (*i as i32 % w) < w.div_euclid(3).max(1)).map(|(i, _)| i as u32).collect();
            mask.drained(&cells, motor.propellant_units)?;
            Some(fuel::Fuel { total_units: motor.propellant_units, burnt_units: 0, cells })
        } else {
            None
        };
        Ok(Self {
            fuel,
            motion: Motion::Flight(mask),
            mass,
            angle_rad,
            spin_rad_s: 0.0,
            travelled_m: 0.0,
            contacted: false,
            contact_s: 0.0,
            contact: capture::ContactState::default(),
            surface_burst_px: None,
            thermal: ThermalState::default(),
            sweep_exhausted: 0,
            handovers: 0,
            initial_units,
            remaining_units: initial_units,
            cp_x_m: mass.com_m[0] as f32 - gun.aero.as_ref().map_or(0.0, |a| a.cp_behind_cg_m),
            thrust_error_rad: 0.0,
            wobble: crate::aero::Wobble::default(),
        })
    }

    pub fn pose(&self, n: &Nade, s: f32) -> Pose {
        let (sin, cos) = self.angle_rad.sin_cos();
        let [cx, cy] = self.mass.com_m.map(|v| v as f32);
        Pose {
            x_m: n.x * s - cos * cx + sin * cy,
            y_m: n.y * s - sin * cx - cos * cy,
            cos,
            sin,
            vx_m_s: n.v[0],
            vy_m_s: n.v[1],
            spin_rad_s: self.spin_rad_s,
            sleeping: false,
        }
    }

    pub fn charge_at(&self, n: &Nade, gun: &Gun, s: f32) -> [f32; 2] {
        if let Some(at) = self.surface_burst_px {
            return at;
        }
        let row = gun.object.as_ref().expect("projectile row");
        let pose = self.pose(n, s);
        let x = row.length_m * row.charge_x_share;
        let y = (gun.diameter_mm * 1e-3 / s).ceil() * s * 0.5;
        [(pose.x_m + pose.cos * x - pose.sin * y) / s, (pose.y_m + pose.sin * x + pose.cos * y) / s]
    }

    pub fn sync(&mut self, n: &mut Nade, m: &impl Matter) -> bool {
        let Motion::Coupled(id) = self.motion else { return true };
        let Some((mass, pose)) = m.body_state(id) else { return false };
        self.mass = mass;
        let [cx, cy] = mass.com_m.map(|v| v as f32);
        n.x = (pose.x_m + pose.cos * cx - pose.sin * cy) / m.pixel_m();
        n.y = (pose.y_m + pose.sin * cx + pose.cos * cy) / m.pixel_m();
        n.v = [pose.vx_m_s, pose.vy_m_s];
        self.angle_rad = pose.sin.atan2(pose.cos);
        self.spin_rad_s = pose.spin_rad_s;
        n.stuck = pose.sleeping;
        true
    }

    pub fn radius_m(&self, row: &Row, gun: &Gun) -> f32 {
        row.length_m.hypot(gun.diameter_mm * 1e-3)
    }

    pub fn retire(&self, m: &mut impl Matter) {
        if let Motion::Coupled(id) = self.motion {
            m.body_take(id);
        }
    }
}

/// A surface-exchange offer; acknowledged joules are credited once, never on submission.
pub struct ThermalRequest {
    pub id: u64,
    pub at_m: [f32; 2],
    pub axis: [f32; 2],
    pub half_size_m: [f32; 2],
    pub casing_k: f32,
    pub capacity_j_k: f32,
    pub conductance_dt_j_k: f32,
    pub surface_area_dt_m2_s: f32,
}

#[derive(Default)]
pub struct ThermalReply {
    pub received_j: f32,
    pub submitted: bool,
    pub wind_m_s: [f32; 2],
    pub has_wind: bool,
}
