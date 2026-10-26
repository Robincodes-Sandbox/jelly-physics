//! The guns and what they fire, from `data/guns.toml` (ADR 0066).

use serde::Deserialize;

pub const GUNS_TOML: &str = include_str!("../../../data/guns.toml");

/// A projectile (ADR 0066): a body decelerated by what it is in.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projectile {
    pub name: String,
    pub mass_kg: f32,
    /// The nose's diameter, m: the presented area at rest is its disc.
    pub diameter_m: f32,
    /// The length over which a flowing nose reaches its area cap, m.
    pub length_m: f32,
    /// The load's published muzzle speed, m/s, for the tests.
    pub speed_m_s: f32,
    /// `Y_p`: past this stress on the nose it flows and its presented area grows, Pa.
    pub strength_pa: f32,
    /// How far the presented area can grow, times the frontal disc: mushroom and yaw together.
    pub area_cap: f32,
    pub cd_air: f32,
    pub source: String,
}

impl Projectile {
    /// The frontal disc, m2.
    pub fn area_m2(&self) -> f32 {
        core::f32::consts::FRAC_PI_4 * self.diameter_m * self.diameter_m
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gun {
    pub name: String,
    pub rate_hz: f32,
    /// The [[projectile]] row it fires, resolved into `round` at load.
    pub projectile: String,
    pub speed_m_s: f32,
    pub spread_rad: f32,
    pub pellets: u32,
    pub fuse_s: Option<f32>,
    #[serde(default)]
    pub frags: u32,
    /// The fragment row a burst throws, resolved into `frag_round`.
    #[serde(default)]
    pub frag: Option<String>,
    /// The explosive a burst carries, kg, and its Gurney constant `sqrt(2E)`, m/s.
    #[serde(default)]
    pub charge_kg: f32,
    #[serde(default)]
    pub gurney_m_s: f32,
    pub source: String,
    #[serde(skip)]
    pub round: Option<Projectile>,
    #[serde(skip)]
    pub frag_round: Option<Projectile>,
}

impl Gun {
    /// The mass of one round or pellet, kg.
    pub fn mass_kg(&self) -> f32 {
        self.round.as_ref().map_or(0.0, |p| p.mass_kg)
    }

    /// The speed a burst throws its fragments at: Gurney's sphere, `sqrt(2E) / sqrt(M/C + 3/5)` with `M` the casing,
    /// the grenade's mass less its charge (Gurney 1943; Cooper, Explosives Engineering), m/s.
    pub fn frag_speed_m_s(&self) -> f32 {
        let casing = (self.mass_kg() - self.charge_kg).max(0.0);
        if self.charge_kg <= 0.0 {
            return 0.0;
        }
        self.gurney_m_s / (casing / self.charge_kg + 0.6).sqrt()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    gun: Vec<Gun>,
    #[serde(default)]
    projectile: Vec<Projectile>,
}

/// The guns and the projectile rows, each gun's rows resolved onto it.
pub struct Guns {
    pub guns: Vec<Gun>,
    pub projectiles: Vec<Projectile>,
}

impl Guns {
    pub fn projectile(&self, name: &str) -> Option<&Projectile> {
        self.projectiles.iter().find(|p| p.name == name)
    }
}

fn in_range(v: &[f32]) -> bool {
    v.iter().all(|v| v.is_finite() && *v >= 0.0)
}

pub fn parse_all(text: &str) -> Result<Guns, String> {
    let mut f: File = toml::from_str(text).map_err(|e| format!("guns.toml: {e}"))?;
    for p in &f.projectile {
        let pos = [p.mass_kg, p.diameter_m, p.length_m, p.area_cap].iter().all(|v| *v > 0.0);
        if !pos || !in_range(&[p.mass_kg, p.diameter_m, p.length_m, p.speed_m_s, p.strength_pa, p.area_cap, p.cd_air]) || p.area_cap < 1.0 {
            return Err(format!("guns.toml: projectile {} has a value out of range", p.name));
        }
    }
    let find = |name: &str| f.projectile.iter().find(|p| p.name == name).cloned();
    let mut guns = std::mem::take(&mut f.gun);
    for g in &mut guns {
        let finite = in_range(&[g.rate_hz, g.speed_m_s, g.spread_rad, g.charge_kg, g.gurney_m_s]);
        if !finite || g.pellets == 0 || g.fuse_s.is_some_and(|f| !(f.is_finite() && f >= 0.0)) {
            return Err(format!("guns.toml: {} has a value out of range", g.name));
        }
        g.round = Some(find(&g.projectile).ok_or_else(|| format!("guns.toml: {} fires {}, which has no row", g.name, g.projectile))?);
        if let Some(name) = &g.frag {
            g.frag_round = Some(find(name).ok_or_else(|| format!("guns.toml: {} bursts into {name}, which has no row", g.name))?);
        }
        if g.frags > 0 && (g.frag_round.is_none() || g.charge_kg <= 0.0 || g.charge_kg >= g.mass_kg()) {
            return Err(format!("guns.toml: {} bursts without a fragment row or a charge lighter than itself", g.name));
        }
    }
    Ok(Guns { guns, projectiles: f.projectile })
}

pub fn parse(text: &str) -> Result<Vec<Gun>, String> {
    parse_all(text).map(|g| g.guns)
}

pub fn builtin() -> Result<Vec<Gun>, String> {
    parse(GUNS_TOML)
}

pub fn builtin_all() -> Result<Guns, String> {
    parse_all(GUNS_TOML)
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
        let all = builtin_all().unwrap();
        let g = &all.guns;
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["rifle", "shotgun", "grenade"]);
        assert!(g[2].fuse_s.is_some() && g[2].frags > 0 && g[2].frag_round.is_some());
        assert!(json(g).starts_with(r#"[{"name":"rifle","rate":11,"pellets":1}"#));
        assert!((g[0].mass_kg() - 0.004).abs() < 1e-9);
        // Gurney's sphere for 60 g of Comp B in a 230 g grenade: about 1460 m/s.
        assert!((g[2].frag_speed_m_s() - 1457.0).abs() < 5.0, "{}", g[2].frag_speed_m_s());
        for name in ["5.56 M855", "7.62 M80", "7.62 M61", "fragment", "grenade", "00 buck"] {
            assert!(all.projectile(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_bad_row_is_refused() {
        let p = "[[projectile]]\nname = \"p\"\nmass_kg = 0.004\ndiameter_m = 0.005\nlength_m = 0.02\nspeed_m_s = 900.0\nstrength_pa = 1.0\narea_cap = 1.0\ncd_air = 0.3\nsource = \"\"\n";
        let gun = |speed: &str, fires: &str| {
            format!("[[gun]]\nname = \"x\"\nrate_hz = 1.0\nprojectile = \"{fires}\"\nspeed_m_s = {speed}\nspread_rad = 0.0\npellets = 1\nsource = \"\"\n{p}")
        };
        assert!(parse(&gun("1.0", "p")).is_ok());
        assert!(parse(&gun("-1.0", "p")).is_err());
        assert!(parse(&gun("1.0", "q")).is_err());
        assert!(parse(&gun("1.0", "p").replace("area_cap = 1.0", "area_cap = 0.5")).is_err());
    }
}
