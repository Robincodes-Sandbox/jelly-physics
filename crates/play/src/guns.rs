//! The guns, from `data/guns.toml`.

use serde::Deserialize;

pub const GUNS_TOML: &str = include_str!("../../../data/guns.toml");

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gun {
    pub name: String,
    pub rate_hz: f32,
    pub mass_kg: f32,
    pub speed_m_s: f32,
    pub spread_rad: f32,
    pub pellets: u32,
    /// Calibre, mm.
    pub diameter_mm: f32,
    /// Powder burnt a shot, g.
    #[serde(default)]
    pub propellant_g: f32,
    pub fuse_s: Option<f32>,
    #[serde(default)]
    pub frags: u32,
    #[serde(default)]
    pub frag_mass_kg: f32,
    #[serde(default)]
    pub frag_speed_m_s: f32,
    #[serde(default = "frag_mm")]
    pub frag_diameter_mm: f32,
    /// Explosive it carries, g TNT equivalent; zero, it only bursts into its fragments.
    #[serde(default)]
    pub charge_g: f32,
    /// A rocket's motor (pixel-game-4#112), if it has one.
    #[serde(default)]
    pub motor: Option<crate::rocket::Motor>,
    #[serde(default)]
    pub object: Option<crate::object::Row>,
    /// A finned round's air forces (#186), if it has them.
    #[serde(default)]
    pub aero: Option<crate::aero::Aero>,
    /// Marker smoke laid along a grenade's path in flight, soot kg and heat J a metre, as puffs this wide, m (a game
    /// choice, so the round can be followed; flight.rs `trail`).
    #[serde(default)]
    pub trail_soot_kg_m: f32,
    #[serde(default)]
    pub trail_heat_j_m: f32,
    #[serde(default = "trail_m")]
    pub trail_radius_m: f32,
    pub source: String,
}

fn frag_mm() -> f32 {
    5.0
}

fn trail_m() -> f32 {
    0.03
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    gun: Vec<Gun>,
    laser: Option<crate::laser::Row>,
    charge: Option<crate::blast::Row>,
}

pub fn parse(text: &str) -> Result<Vec<Gun>, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("guns.toml: {e}"))?;
    for g in &f.gun {
        let finite = [g.rate_hz, g.mass_kg, g.speed_m_s, g.spread_rad, g.frag_mass_kg, g.frag_speed_m_s, g.propellant_g, g.frag_diameter_mm]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0);
        if g.object.as_ref().is_some_and(|o| !o.valid()) {
            return Err(format!("guns.toml: {} object row invalid", g.name));
        }
        if g.fuse_s.is_some() != g.object.is_some() {
            return Err(format!("guns.toml: {} fused gun requires an object row", g.name));
        }
        if g.motor.as_ref().is_some_and(|m| !m.valid(g.mass_kg)) {
            return Err(format!("guns.toml: {}'s motor has a value out of range", g.name));
        }
        if g.aero.as_ref().is_some_and(|a| !a.valid()) || g.aero.is_some() && g.object.is_none() {
            return Err(format!("guns.toml: {}'s aero row is out of range or has no object", g.name));
        }
        if !finite
            || g.mass_kg <= 0.0
            || g.diameter_mm <= 0.0
            || g.pellets == 0
            || g.pellets > 16
            || g.frags > 64
            || g.fuse_s.is_some_and(|f| !(f.is_finite() && f >= 0.0))
        {
            return Err(format!("guns.toml: {} has a value out of range", g.name));
        }
    }
    Ok(f.gun)
}

pub fn builtin() -> Result<Vec<Gun>, String> {
    parse(GUNS_TOML)
}

/// The laser cannon's row (pixel-game-4#111), `[laser]` in `data/guns.toml`.
pub fn laser(text: &str) -> Result<crate::laser::Row, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("guns.toml: {e}"))?;
    let r = f.laser.ok_or("guns.toml: no [laser]")?;
    let v = [
        r.power_w,
        r.power_min_w,
        r.power_max_w,
        r.diameter_mm,
        r.diameter_min_mm,
        r.diameter_max_mm,
        r.fusion_j_kg,
        r.eject_m_s,
        r.char_below_kg_m3,
        r.gasify_j_kg,
        r.soot_share,
    ];
    if !v.iter().all(|v| v.is_finite() && *v >= 0.0) || r.power_min_w <= 0.0 || r.diameter_min_mm <= 0.0 || r.soot_share > 1.0 {
        return Err("guns.toml: [laser] has a value out of range".into());
    }
    Ok(r)
}

pub fn charge(text: &str) -> Result<crate::blast::Row, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("guns.toml: {e}"))?;
    let r = f.charge.ok_or("guns.toml: no [charge]")?;
    let v = [r.tnt_j_kg, r.crater_share, r.throw_share, r.heat_share, r.soot_kg_kg, r.fireball_m_kg3, r.charge_min_g, r.charge_max_g];
    if !v.iter().all(|v| v.is_finite() && *v >= 0.0) || r.crater_share + r.throw_share + r.heat_share > 1.0 || r.charge_min_g > r.charge_max_g {
        return Err("guns.toml: [charge] has a value out of range".into());
    }
    Ok(r)
}

/// Names a row once had, and the row that answers to them now: the RPG was "rocket" until #186.
pub const LEGACY: [(&str, &str); 1] = [("rocket", "rpg")];

/// The row called `name`, or the one that answers to it under an old name.
pub fn index(guns: &[Gun], name: &str) -> Option<usize> {
    let name = LEGACY.iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new);
    guns.iter().position(|g| g.name == name)
}

/// The rows the page draws its bar and figure from, as JSON: name, rate, pellets and the fuse where there is one.
pub fn json(guns: &[Gun]) -> String {
    let rows: Vec<String> = guns
        .iter()
        .map(|g| {
            let fuse = g.fuse_s.map_or(String::new(), |f| format!(r#","fuse":{f},"charge":{}"#, g.charge_g));
            format!(r#"{{"name":"{}","rate":{},"pellets":{}{fuse}}}"#, g.name, g.rate_hz, g.pellets)
        })
        .collect();
    format!("[{}]", rows.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_guns_load() {
        let g = builtin().unwrap();
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["rifle", "shotgun", "grenade", "pistol", "launcher", "rpg", "micromissile"]);
        assert_eq!(index(&g, "rocket"), index(&g, "rpg"));
        assert!(g[2].fuse_s.is_some() && g[2].frags > 0);
        assert!(json(&g).starts_with(r#"[{"name":"rifle","rate":13,"pellets":1}"#));
    }

    #[test]
    fn a_bad_row_is_refused() {
        let bad = "[[gun]]\nname = \"x\"\nrate_hz = 1.0\nmass_kg = -1.0\ndiameter_mm = 5.0\nspeed_m_s = 1.0\nspread_rad = 0.0\npellets = 1\nsource = \"\"\n";
        assert!(parse(bad).is_err());
    }
}
