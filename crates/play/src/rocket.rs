//! A rocket's motor (pixel-game-4#112): a grenade that carries propellant. It leaves the launcher at the booster's
//! speed, the motor lights `delay_s` later and burns its propellant evenly over `burn_s`, pushing along the rocket's
//! path. Each tick's push is Tsiolkovsky's over the propellant burnt in it, dv = c ln(m_before / m_after) with c the
//! effective exhaust speed, so at burn-out the rocket has gained c ln(m0 / (m0 - m_p)) less what gravity took.
//!
//! The exhaust goes into the air: the propellant's chemical energy less what the rocket gained in kinetic energy is
//! heat (the jet's own kinetic energy ends as heat in the air too), with the propellant's soot, laid along the tick's
//! path in puffs. The world is a slab one pixel thick, so each puff carries the slab's slice of a plume of radius
//! `plume_m`: 3 s / (4 r) of it.

use serde::Deserialize;

/// Most puffs one tick's exhaust is laid in: a fixed ceiling, whatever the speed.
pub const EXHAUST_PUFFS_MAX: usize = 16;
/// Exhaust puffs are laid this far apart along the path, pixels.
const EXHAUST_PUFF_PX: f32 = 12.0;

/// A rocket motor's row, `[gun.motor]` in `data/guns.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motor {
    /// Propellant, kg.
    pub propellant_units: u64,
    /// Effective exhaust speed, m/s: specific impulse times g0.
    pub exhaust_m_s: f32,
    pub burn_s: f32,
    /// From launch to the motor lighting, s.
    pub delay_s: f32,
    /// Chemical energy of the propellant, J/kg.
    pub energy_j_kg: f32,
    /// Soot a kilogram of propellant leaves, kg.
    pub soot_kg_kg: f32,
    /// The plume's radius, m.
    pub plume_m: f32,
    /// The booster's charge, kg: burnt in the tube at the shot, its gas out of both ends (the launcher is recoilless).
    #[serde(default)]
    pub booster_kg: f32,
    /// The tube's length, m: the backblast leaves its rear end.
    #[serde(default)]
    pub tube_m: f32,
    /// While it burns the motor carries the rocket's weight, so it flies its line however slow (a game choice: the
    /// propellant that would take is not in the account).
    #[serde(default)]
    pub holds_weight: bool,
    pub source: String,
}

impl Motor {
    pub fn propellant_kg(&self) -> f32 {
        (self.propellant_units as f64 * jp_bodies::KG_PER_UNIT) as f32
    }
    /// Whether the values are usable: finite, the propellant less than the rocket's `mass_kg`, a burn that lasts.
    pub fn valid(&self, mass_kg: f32) -> bool {
        let v =
            [self.propellant_kg(), self.exhaust_m_s, self.burn_s, self.delay_s, self.energy_j_kg, self.soot_kg_kg, self.plume_m, self.booster_kg, self.tube_m];
        v.iter().all(|x| x.is_finite() && *x >= 0.0) && self.propellant_kg() < mass_kg && self.burn_s > 0.0
    }

    /// Propellant burnt by `age_s` after launch, kg.
    pub fn burnt_kg(&self, age_s: f32) -> f32 {
        self.propellant_kg() * ((age_s - self.delay_s) / self.burn_s).clamp(0.0, 1.0)
    }

    /// Whether the motor is burning at `age_s`.
    pub fn burning(&self, age_s: f32) -> bool {
        age_s >= self.delay_s && age_s < self.delay_s + self.burn_s
    }

    /// The speed a rocket of `mass_kg` gains over the whole burn, gravity aside, m/s.
    pub fn delta_v(&self, mass_kg: f32) -> f32 {
        self.exhaust_m_s * (mass_kg / (mass_kg - self.propellant_kg())).ln()
    }
}

/// What one tick of a motor did: the rocket's speed gained along its path, m/s, and the exhaust's heat J and soot kg in
/// three dimensions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Burn {
    pub dv: f32,
    pub heat_j: f32,
    pub soot_kg: f32,
}

/// One tick of `dt` of a motor on a rocket of `mass_kg` at launch, `age_s` old at the tick's start, moving at `speed`.
pub fn burn(motor: &Motor, mass_kg: f32, age_s: f32, speed: f32, dt: f32) -> Burn {
    let (b0, b1) = (motor.burnt_kg(age_s), motor.burnt_kg(age_s + dt));
    let dm = b1 - b0;
    if dm <= 0.0 {
        return Burn::default();
    }
    let (m0, m1) = (mass_kg - b0, mass_kg - b1);
    let dv = motor.exhaust_m_s * (m0 / m1).ln();
    // The rocket's kinetic energy before and after, at the mass it then has.
    let gained = 0.5 * m1 * (speed + dv).powi(2) - 0.5 * m0 * speed * speed;
    Burn { dv, heat_j: (dm * motor.energy_j_kg - gained).max(0.0), soot_kg: dm * motor.soot_kg_kg }
}

/// The puffs a tick's exhaust is laid in along the path from `from` to `to` world pixels: x, y, radius m, and the
/// slab's slice of `b`'s soot kg and heat J, shared evenly.
pub fn exhaust(motor: &Motor, b: Burn, from: [f32; 2], to: [f32; 2], pixel_m: f32) -> Vec<[f32; 5]> {
    if b.heat_j <= 0.0 && b.soot_kg <= 0.0 || motor.plume_m <= 0.0 {
        return Vec::new();
    }
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    let n = ((len / EXHAUST_PUFF_PX).ceil() as usize).clamp(1, EXHAUST_PUFFS_MAX);
    let slice = (3.0 * pixel_m / (4.0 * motor.plume_m)).min(1.0);
    let share = slice / n as f32;
    (0..n)
        .map(|k| {
            let f = (k as f32 + 0.5) / n as f32;
            [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f, motor.plume_m, b.soot_kg * share, b.heat_j * share]
        })
        .collect()
}

/// The booster's gas at a shot of `gun` from (x, y) world pixels aimed `aim_rad`: its charge's energy less the rocket's
/// kinetic energy at the muzzle is heat, with its soot, half at the muzzle and half out of the tube's rear; the slab's
/// slice of each, as [`exhaust`]'s puffs.
pub fn boost(motor: &Motor, gun: &crate::Gun, (x, y): (f32, f32), aim_rad: f32, pixel_m: f32) -> Vec<[f32; 5]> {
    if motor.booster_kg <= 0.0 || motor.plume_m <= 0.0 || pixel_m <= 0.0 {
        return Vec::new();
    }
    let heat = (motor.booster_kg * motor.energy_j_kg - 0.5 * gun.mass_kg * gun.speed_m_s * gun.speed_m_s).max(0.0);
    let half = 0.5 * (3.0 * pixel_m / (4.0 * motor.plume_m)).min(1.0);
    let (soot, heat) = (motor.booster_kg * motor.soot_kg_kg * half, heat * half);
    let back = motor.tube_m / pixel_m;
    let (bx, by) = (x - aim_rad.cos() * back, y - aim_rad.sin() * back);
    vec![[x, y, motor.plume_m, soot, heat], [bx, by, motor.plume_m, soot, heat]]
}
