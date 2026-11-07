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
    /// A real weapon at every scale (pixel-game-4#243): `at_scale` leaves the row as it is and only labels it, for a
    /// gun that rides on a host already at the world's scale (the tank's coax, data/mounts.toml).
    #[serde(default)]
    pub unscaled: bool,
    /// The real weapon this row is at a world scale (pixel-game-4#218), `[[gun.at]]`: the label the palette shows there.
    #[serde(default)]
    pub at: Vec<At>,
    /// The label at the scale the row was taken to (`at_scale`), empty at the game's own.
    #[serde(skip)]
    pub label: String,
}

/// A gun row's real equivalent at a world scale.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct At {
    pub scale: f32,
    pub label: String,
    pub source: String,
}

/// `g` at world scale `k` (pixel-game-4#218), by the laws rather than by hand: lengths k times, masses and charges k^3
/// (a blast's and a crater's radius go as the charge's cube root, Hopkinson-Cranz), speeds sqrt(k) and times sqrt(k)
/// (Froude: the same arc in pixels under the same gravity). Fragments keep their speed (Gurney's: set by the ratio
/// of charge to case, not the size) and take k^3 the mass. The trail's soot and heat a metre go as its section, k^2. A
/// motor's propellant goes as the mass and its exhaust as the speeds, so its push keeps the same share of the weight.
/// The flying object row goes the same way: mass k^3, lengths k, times sqrt(k). A finned round's air forces (`aero`)
/// keep their coefficients and angles; with the air's density unchanged, drag and normal force go as v^2 d^2, k^3 like
/// the weight, so the centre of pressure's lever goes as k and the tip-off rate as 1/sqrt(k), Froude's clock.
/// At k = 1 the row is unchanged.
pub fn at_scale(g: &Gun, k: f32) -> Gun {
    let mut g = g.clone();
    if k == 1.0 {
        return g;
    }
    if g.unscaled {
        // Drawn at x10 (ADR 0107): below it the row goes with its host by the toy factor k / 10, so it keeps its size
        // against the tank as at x10; at x10 and above it is the real weapon, as before.
        let label = g.at.iter().find(|a| (a.scale - k).abs() < 1e-3 * k).map_or_else(|| g.name.clone(), |a| a.label.clone());
        if k < TOY_DRAWN_AT {
            g = by_laws(g, k / TOY_DRAWN_AT);
        }
        g.label = label;
        return g;
    }
    g = by_laws(g, k);
    g.label = g.at.iter().find(|a| (a.scale - k).abs() < 1e-3 * k).map_or_else(|| format!("{} x{k}", g.name), |a| a.label.clone());
    g
}

/// The world scale the vehicles and the `unscaled` rows are drawn at (ADR 0107): x10, where the tank is the real one.
/// Below it they take the laws by `k / TOY_DRAWN_AT`, so they look as at x10 in pixels.
pub const TOY_DRAWN_AT: f32 = 10.0;

/// The toy factor at world scale `k` (ADR 0107): k / 10 below x10, 1 at and above it.
pub fn toy_factor(k: f32) -> f32 {
    (k / TOY_DRAWN_AT).min(1.0)
}

/// `g` taken by the scale laws of `at_scale` by factor `k`, the label left as it is.
fn by_laws(mut g: Gun, k: f32) -> Gun {
    let (l, m, v) = (k, k * k * k, k.sqrt());
    g.rate_hz /= v;
    g.mass_kg *= m;
    g.speed_m_s *= v;
    g.diameter_mm *= l;
    g.propellant_g *= m;
    g.fuse_s = g.fuse_s.map(|f| f * v);
    g.frag_mass_kg *= m;
    g.frag_diameter_mm *= l;
    g.charge_g *= m;
    g.trail_soot_kg_m *= l * l;
    g.trail_heat_j_m *= l * l;
    g.trail_radius_m *= l;
    if let Some(mo) = &mut g.motor {
        mo.propellant_units = units_at(mo.propellant_units, k);
        mo.booster_kg *= m;
        mo.exhaust_m_s *= v;
        mo.burn_s *= v;
        mo.delay_s *= v;
        mo.plume_m *= l;
        mo.tube_m *= l;
    }
    // The flying object (ADR 0096): its mass in units by k^3 exactly, its length and arming distance k, its fuze's
    // delay and self-destruct by Froude's clock. Cook-off, the casing's share and the thermal rows are the material's.
    if let Some(o) = &mut g.object {
        o.mass_units = units_at(o.mass_units, k);
        o.length_m *= l;
        o.arming_m *= l;
        o.delay_s *= v;
        o.self_destruct_s *= v;
    }
    // Drag, normal-force and crossflow coefficients and the thrust-axis error are the shape's, unchanged.
    if let Some(a) = &mut g.aero {
        a.cp_behind_cg_m *= l;
        a.tip_off_rad_s /= v;
    }
    g
}

/// `u` mass units at world scale `k`: k^3 times, in integers when k is a whole number so mass stays exact.
fn units_at(u: u64, k: f32) -> u64 {
    if k.fract() == 0.0 && k >= 1.0 {
        let k = k as u64;
        u.checked_mul(k * k * k).expect("mass units overflow at this world scale")
    } else {
        (u as f64 * f64::from(k).powi(3)).round() as u64
    }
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
            let label = if g.label.is_empty() { String::new() } else { format!(r#","label":"{}""#, g.label.replace('"', "'")) };
            format!(r#"{{"name":"{}","rate":{},"pellets":{}{fuse}{label}}}"#, g.name, g.rate_hz, g.pellets)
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
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["rifle", "shotgun", "grenade", "pistol", "launcher", "rpg", "coax", "micromissile"]);
        assert_eq!(index(&g, "rocket"), index(&g, "rpg"));
        assert!(g[2].fuse_s.is_some() && g[2].frags > 0);
        assert!(json(&g).starts_with(r#"[{"name":"rifle","rate":13,"pellets":1}"#));
    }

    #[test]
    fn a_world_scale_takes_the_rows_by_the_laws() {
        let g = builtin().unwrap();
        let l = g.iter().find(|g| g.name == "grenade").unwrap();
        assert_eq!(format!("{:?}", at_scale(l, 1.0)), format!("{l:?}"));
        let x10 = at_scale(l, 10.0);
        assert!((x10.mass_kg / l.mass_kg - 1000.0).abs() < 0.1 && (x10.speed_m_s / l.speed_m_s - 10f32.sqrt()).abs() < 1e-4);
        assert!((x10.diameter_mm - 400.0).abs() < 1e-3 && x10.frag_speed_m_s == l.frag_speed_m_s && !x10.label.is_empty());
        let coax = g.iter().find(|g| g.name == "coax").unwrap();
        let c10 = at_scale(coax, 10.0);
        for name in ["rpg", "launcher"] {
            let r = g.iter().find(|g| g.name == name).unwrap();
            for k in [10.0, 100.0] {
                let s = at_scale(r, k);
                assert!(s.mass_kg == r.mass_kg && s.speed_m_s == r.speed_m_s && s.diameter_mm == r.diameter_mm && s.charge_g == r.charge_g, "{name} x{k}");
                let (o, so) = (r.object.as_ref().unwrap(), s.object.as_ref().unwrap());
                assert!(so.mass_units == o.mass_units && so.length_m == o.length_m, "{name} x{k} object");
                assert!(s.motor.as_ref().map(|m| m.propellant_units) == r.motor.as_ref().map(|m| m.propellant_units));
            }
        }
        assert!(c10.mass_kg == coax.mass_kg && c10.speed_m_s == coax.speed_m_s && c10.rate_hz == coax.rate_hz && c10.label == "7.62 mm coax MG");
        // The laws, on the launcher and the rpg as if they were scaled rows (their own rows are `unscaled`, above).
        let l = Gun { unscaled: false, ..g.iter().find(|g| g.name == "launcher").unwrap().clone() };
        let x10 = at_scale(&l, 10.0);
        let (o, o10) = (l.object.as_ref().unwrap(), x10.object.as_ref().unwrap());
        assert_eq!(o10.mass_units, o.mass_units * 1000);
        assert!((o10.length_m / o.length_m - 10.0).abs() < 1e-4 && (o10.self_destruct_s / o.self_destruct_s - 10f32.sqrt()).abs() < 1e-4);
        let r = &Gun { unscaled: false, ..g[index(&g, "rpg").unwrap()].clone() };
        let (mo, a) = (r.motor.as_ref().unwrap(), r.aero.as_ref().unwrap());
        for (k, cube) in [(10.0f32, 1_000u64), (1000.0, 1_000_000_000)] {
            let rk = at_scale(r, k);
            let (mok, ak) = (rk.motor.as_ref().unwrap(), rk.aero.as_ref().unwrap());
            assert_eq!(mok.propellant_units, mo.propellant_units * cube);
            assert_eq!(rk.object.as_ref().unwrap().mass_units, r.object.as_ref().unwrap().mass_units * cube);
            assert!((mok.delay_s / mo.delay_s - k.sqrt()).abs() < 1e-3 * k.sqrt() && (mok.burn_s / mo.burn_s - k.sqrt()).abs() < 1e-3 * k.sqrt());
            assert!((ak.cp_behind_cg_m / a.cp_behind_cg_m - k).abs() < 1e-4 * k && (ak.tip_off_rad_s * k.sqrt() / a.tip_off_rad_s - 1.0).abs() < 1e-4);
            assert!(ak.cd == a.cd && ak.cn_alpha == a.cn_alpha && ak.crossflow_cd == a.crossflow_cd && ak.thrust_error_rad == a.thrust_error_rad);
            assert!(mok.valid(rk.mass_kg) && ak.valid());
        }
    }

    #[test]
    fn a_bad_row_is_refused() {
        let bad = "[[gun]]\nname = \"x\"\nrate_hz = 1.0\nmass_kg = -1.0\ndiameter_mm = 5.0\nspeed_m_s = 1.0\nspread_rad = 0.0\npellets = 1\nsource = \"\"\n";
        assert!(parse(bad).is_err());
    }
}
