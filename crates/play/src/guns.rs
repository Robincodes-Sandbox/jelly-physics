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
    pub source: String,
}

fn frag_mm() -> f32 {
    5.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    gun: Vec<Gun>,
}

pub fn parse(text: &str) -> Result<Vec<Gun>, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("guns.toml: {e}"))?;
    for g in &f.gun {
        let finite = [g.rate_hz, g.mass_kg, g.speed_m_s, g.spread_rad, g.frag_mass_kg, g.frag_speed_m_s, g.propellant_g, g.frag_diameter_mm]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0);
        if !finite || g.mass_kg <= 0.0 || g.diameter_mm <= 0.0 || g.pellets == 0 || g.fuse_s.is_some_and(|f| !(f.is_finite() && f >= 0.0)) {
            return Err(format!("guns.toml: {} has a value out of range", g.name));
        }
    }
    Ok(f.gun)
}

pub fn builtin() -> Result<Vec<Gun>, String> {
    parse(GUNS_TOML)
}

/// The rows the page draws its bar and figure from, as JSON: name, rate, pellets and the fuse where there is one.
pub fn json(guns: &[Gun]) -> String {
    let rows: Vec<String> = guns
        .iter()
        .map(|g| {
            let fuse = g.fuse_s.map_or(String::new(), |f| format!(r#","fuse":{f}"#));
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
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["rifle", "shotgun", "grenade", "pistol"]);
        assert!(g[2].fuse_s.is_some() && g[2].frags > 0);
        assert!(json(&g).starts_with(r#"[{"name":"rifle","rate":13,"pellets":1}"#));
    }

    #[test]
    fn a_bad_row_is_refused() {
        let bad = "[[gun]]\nname = \"x\"\nrate_hz = 1.0\nmass_kg = -1.0\ndiameter_mm = 5.0\nspeed_m_s = 1.0\nspread_rad = 0.0\npellets = 1\nsource = \"\"\n";
        assert!(parse(bad).is_err());
    }
}
