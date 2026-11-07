//! A finned round's air forces in the plane of the world (#186, #236): drag along the air-relative velocity, a normal
//! force across the body acting at the centre of pressure behind the centre of mass, and the pitch damping the fins
//! give as the body turns. The normal force is Jorgensen's slender-body form (NASA TR R-474, 1977): the linear slope
//! `cn_alpha sin a cos a` plus the crossflow drag of the body's planform, `crossflow_cd (L d / A) sin a |sin a|`, so a
//! round knocked broadside is braked like a cylinder across the flow and one flying backwards is turned round by it.
//! Thrust follows the body's axis, turned off it by the round's own thrust-axis error. Pitch only: the world is a slab.

use serde::Deserialize;

/// A round's aerodynamic row, `[gun.aero]` in `data/guns.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aero {
    /// Drag coefficient on the largest cross-section, along the air-relative velocity.
    pub cd: f32,
    /// Normal-force slope, per radian of angle of attack, on the same area.
    pub cn_alpha: f32,
    /// Crossflow drag coefficient of the body's planform (length times diameter).
    pub crossflow_cd: f32,
    /// Centre of pressure behind the launch centre of mass, m; fixed in the body, so burning propellant out of the
    /// tail moves the centre of mass forward and lengthens the lever.
    pub cp_behind_cg_m: f32,
    /// Largest launch pitch rate (tip-off), rad/s; each round draws one, uniform within plus or minus this.
    pub tip_off_rad_s: f32,
    /// Largest angle between the thrust line and the body's axis, rad; each round draws one, uniform within plus or
    /// minus this, fixed for its flight.
    pub thrust_error_rad: f32,
    /// Largest swing of the thrust line about that error while the motor burns, rad (#236): a small motor's jet wandering
    /// round its axis. Each round draws its own amplitude (half to all of this), frequency and phase; zero, a steady jet.
    #[serde(default)]
    pub wobble_rad: f32,
    /// The swing's middle frequency, Hz; each round's is drawn within a quarter either side.
    #[serde(default)]
    pub wobble_hz: f32,
    pub source: String,
}

impl Aero {
    pub fn valid(&self) -> bool {
        [self.cd, self.cn_alpha, self.crossflow_cd, self.cp_behind_cg_m, self.tip_off_rad_s, self.thrust_error_rad, self.wobble_rad, self.wobble_hz]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.0)
    }
}

/// One round's swing of its thrust line, drawn at launch: amplitude rad, angular frequency rad/s, phase rad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wobble {
    pub amplitude_rad: f32,
    pub omega_rad_s: f32,
    pub phase_rad: f32,
}

impl Wobble {
    /// A round's swing from three uniform draws in [0, 1): amplitude from half to all of the row's, frequency within a
    /// quarter of it either side, any phase.
    pub fn draw(a: &Aero, u: [f32; 3]) -> Wobble {
        Wobble {
            amplitude_rad: a.wobble_rad * (0.5 + 0.5 * u[0]),
            omega_rad_s: std::f32::consts::TAU * a.wobble_hz * (0.75 + 0.5 * u[1]),
            phase_rad: std::f32::consts::TAU * u[2],
        }
    }
    /// The thrust line's angle off the round's fixed error at `age_s` after launch, rad.
    pub fn at(&self, age_s: f32) -> f32 {
        self.amplitude_rad * (self.omega_rad_s * age_s + self.phase_rad).sin()
    }
}

/// The body a force acts on, in SI.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub mass_kg: f32,
    pub inertia_kg_m2: f32,
    /// Largest diameter, m.
    pub diameter_m: f32,
    pub length_m: f32,
    /// Centre of pressure ahead of the centre of mass, m: negative where it is behind (stable).
    pub cp_ahead_m: f32,
}

/// The air a body flies through: its own velocity and its density.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub wind_m_s: [f32; 2],
    pub kg_m3: f32,
}

/// One step's change in velocity and spin from the air, and the angle of attack it saw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    pub dv: [f32; 2],
    pub dspin: f32,
    pub alpha_rad: f32,
}

/// The air's forces over `dt` on a body at `angle_rad` moving at `v` and turning at `spin`, in `air`.
pub fn step(a: &Aero, b: Body, angle_rad: f32, spin: f32, v: [f32; 2], air: Air, dt: f32) -> Step {
    let (wind, rho) = (air.wind_m_s, air.kg_m3);
    let rel = [v[0] - wind[0], v[1] - wind[1]];
    let speed = rel[0].hypot(rel[1]);
    if speed <= 0.0 || b.mass_kg <= 0.0 || b.inertia_kg_m2 <= 0.0 {
        return Step::default();
    }
    let area = std::f32::consts::FRAC_PI_4 * b.diameter_m * b.diameter_m;
    let planform = b.length_m * b.diameter_m;
    let q = 0.5 * rho * speed * speed;
    let alpha = wrap(angle_rad - rel[1].atan2(rel[0]));
    let (sa, ca) = alpha.sin_cos();
    let cn = a.cn_alpha * sa * ca + a.crossflow_cd * planform / area * sa * sa.abs();
    let (sin, cos) = angle_rad.sin_cos();
    let normal = [-sin, cos];
    let drag = q * area * a.cd / speed;
    let force = [-drag * rel[0] + q * area * cn * normal[0], -drag * rel[1] + q * area * cn * normal[1]];
    // The normal force at the centre of pressure, and the damping of the same slope seen by a lever turning at `spin`.
    let lever = b.cp_ahead_m;
    let torque = lever * q * area * cn - 0.5 * rho * speed * area * a.cn_alpha * lever * lever * spin;
    Step { dv: [force[0] / b.mass_kg * dt, force[1] / b.mass_kg * dt], dspin: torque / b.inertia_kg_m2 * dt, alpha_rad: alpha }
}

/// A thrust impulse's change in velocity and spin: `dv` m/s along the body's axis at `angle_rad`, turned `error_rad`
/// off it, acting at the nozzle `nozzle_behind_m` behind the centre of mass.
pub fn thrust(b: Body, angle_rad: f32, error_rad: f32, dv: f32, nozzle_behind_m: f32) -> Step {
    let (sin, cos) = (angle_rad + error_rad).sin_cos();
    let lateral = b.mass_kg * dv * error_rad.sin();
    Step { dv: [cos * dv, sin * dv], dspin: -nozzle_behind_m * lateral / b.inertia_kg_m2.max(f32::MIN_POSITIVE), alpha_rad: 0.0 }
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let r = (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI;
    if r <= -std::f32::consts::PI { r + t } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Aero {
        Aero {
            cd: 0.9,
            cn_alpha: 2.0,
            crossflow_cd: 1.2,
            cp_behind_cg_m: 0.15,
            tip_off_rad_s: 0.0,
            thrust_error_rad: 0.0,
            wobble_rad: 0.0,
            wobble_hz: 0.0,
            source: String::new(),
        }
    }
    fn still() -> Air {
        Air { wind_m_s: [0.0; 2], kg_m3: 1.204 }
    }
    fn body() -> Body {
        Body { mass_kg: 2.2, inertia_kg_m2: 0.157, diameter_m: 0.085, length_m: 0.925, cp_ahead_m: -0.15 }
    }

    #[test]
    fn nose_on_it_is_only_drag_and_a_turned_nose_is_pushed_back() {
        let s = step(&row(), body(), 0.0, 0.0, [200.0, 0.0], still(), 1e-3);
        let drag = 0.5 * 1.204 * 200.0 * 200.0 * std::f32::consts::FRAC_PI_4 * 0.085 * 0.085 * 0.9 / 2.2 * 1e-3;
        assert!((s.dv[0] + drag).abs() < 1e-6 && s.dv[1] == 0.0 && s.dspin == 0.0, "{s:?}");
        // Nose up: the normal force lifts it and turns the nose back down; nose down, the mirror.
        let up = step(&row(), body(), 0.02, 0.0, [200.0, 0.0], still(), 1e-3);
        let down = step(&row(), body(), -0.02, 0.0, [200.0, 0.0], still(), 1e-3);
        assert!(up.dv[1] > 0.0 && up.dspin < 0.0 && (up.dspin + down.dspin).abs() < 1e-6 * up.dspin.abs(), "{up:?} {down:?}");
        // A side wind is an angle of attack: the nose turns into it.
        let wind = step(&row(), body(), 0.0, 0.0, [200.0, 0.0], Air { wind_m_s: [0.0, -4.0], kg_m3: 1.204 }, 1e-3);
        assert!(wind.alpha_rad < 0.0 && wind.dspin > 0.0, "{wind:?}");
        // Turning, the fins resist it.
        let turning = step(&row(), body(), 0.0, 1.0, [200.0, 0.0], still(), 1e-3);
        assert!(turning.dspin < 0.0, "{turning:?}");
    }

    #[test]
    fn broadside_the_crossflow_brakes_it_harder_than_nose_on() {
        let nose = step(&row(), body(), 0.0, 0.0, [50.0, 0.0], still(), 1e-3);
        let side = step(&row(), body(), std::f32::consts::FRAC_PI_2, 0.0, [50.0, 0.0], still(), 1e-3);
        assert!(side.dv[0] < 10.0 * nose.dv[0], "{nose:?} {side:?}");
    }

    #[test]
    fn a_thrust_error_turns_the_round_off_its_axis() {
        let t = thrust(body(), 0.0, 0.001, 1.0, 0.45);
        assert!(t.dv[1] > 0.0 && t.dspin < 0.0, "{t:?}");
        assert_eq!(thrust(body(), 0.0, 0.0, 1.0, 0.45).dspin, 0.0);
    }
}
