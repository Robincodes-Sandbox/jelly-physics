//! Weapon mounts (pixel-game-4#243, ADR 0104): what each host carries, read from `data/mounts.toml`, and a shot from
//! a host's gun station with its recoil through the host's body.
//!
//! A host is a body of jp-bodies with a muzzle (`Bodies::muzzle`): the tank and the placed turret. Its weapons are
//! rows of data/guns.toml, flown by the game as any shot (`Play::fire`); the host takes back the momentum the shot
//! carried, the rounds' and grenades' m v summed as vectors, through its gun (`Bodies::recoil_ns`), so a host and what
//! it fired carry no momentum between them. Each mount's reload and magazine are its controller's to keep, per host
//! (public/viewer/mount.js); nothing here reads the player's input.
//
// POTENTIAL: the mount's trigger, reload and magazine could move here from mount.js, so machine controllers (enemies,
// the case harness) fire by the same law without a page.

use crate::Play;
use crate::guns::{self, Gun};
use jp_bodies::Bodies;
use serde::Deserialize;

pub const MOUNTS_TOML: &str = include_str!("../../../data/mounts.toml");

/// The beam's row name: guns.toml's `[laser]`, not a gun row.
pub const LASER: &str = "laser";
/// Matter rows (pixel-game-4#265): a stream held on, and a blob a shot, of a material, flown by the solver.
pub const STREAM: &str = "stream";
pub const BLOB: &str = "blob";
/// A matter row's material when it is whatever the page has selected.
pub const PALETTE: &str = "palette";
/// The least power a shot is fired at (pixel-game-4#266): a tenth of the row's muzzle speed.
pub const POWER_MIN: f32 = 0.1;

/// One weapon on a host.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub name: String,
    /// A gun row's name, or `LASER`.
    pub row: String,
    /// Rounds before a reload; 0, fed.
    pub magazine: u32,
    pub reload_s: f32,
    pub source: String,
    /// A matter row's material: a palette name, or `PALETTE`.
    #[serde(default)]
    pub material: Option<String>,
    /// A matter row's muzzle speed at the reference 1.5 cm pixel, m/s; sqrt(k) at world scale k.
    #[serde(default)]
    pub speed_m_s: Option<f32>,
    /// A stream's width, pixels.
    #[serde(default)]
    pub width_px: Option<u32>,
    /// The widest a stream may be set to, pixels (`sprayer::widths`); none, its `width_px` alone.
    #[serde(default)]
    pub width_max_px: Option<u32>,
    /// A blob's mass at the reference pixel, kg (a slice one pixel deep); k^3 at world scale k.
    #[serde(default)]
    pub blob_kg: Option<f32>,
}

impl Weapon {
    /// Whether the row fires matter (`STREAM`, `BLOB`) rather than a gun row or the beam.
    pub fn is_matter(&self) -> bool {
        self.row == STREAM || self.row == BLOB
    }

    /// The matter row's muzzle speed at world scale `k`, m/s: Froude's sqrt(k), the same arc in pixels.
    pub fn speed_at(&self, k: f32) -> f32 {
        self.speed_m_s.unwrap_or(0.0) * k.max(0.0).sqrt()
    }

    /// The blob's mass at world scale `k`, kg: k^3, the same pixels.
    pub fn blob_kg_at(&self, k: f32) -> f32 {
        self.blob_kg.unwrap_or(0.0) * k * k * k
    }
}

/// What a kind of host carries.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub kind: String,
    pub source: String,
    /// The lay limits of a host that sets its own, degrees from its horizon (the test range's mount); absent, the
    /// kind's own in jp-bodies.
    #[serde(default)]
    pub elev_min_deg: Option<f32>,
    #[serde(default)]
    pub elev_max_deg: Option<f32>,
    pub weapon: Vec<Weapon>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    host: Vec<Host>,
}

/// The hosts in `text`, each weapon's row checked against `guns`.
pub fn parse(text: &str, guns: &[Gun]) -> Result<Vec<Host>, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("mounts.toml: {e}"))?;
    for h in &f.host {
        if h.weapon.is_empty() {
            return Err(format!("mounts.toml: {} carries nothing", h.kind));
        }
        for w in &h.weapon {
            if w.is_matter() {
                check_matter(&h.kind, w)?;
            } else if w.row != LASER && guns::index(guns, &w.row).is_none() {
                return Err(format!("mounts.toml: {}'s {} names no gun row {}", h.kind, w.name, w.row));
            }
            if !(w.reload_s.is_finite() && w.reload_s >= 0.0) || w.magazine > 0 && w.reload_s == 0.0 {
                return Err(format!("mounts.toml: {}'s {} has a reload out of range", h.kind, w.name));
            }
        }
    }
    Ok(f.host)
}

/// A matter row names its material and a speed above zero, a stream its width, a blob its mass.
fn check_matter(kind: &str, w: &Weapon) -> Result<(), String> {
    let bad = |what: &str| Err(format!("mounts.toml: {kind}'s {} {what}", w.name));
    if w.material.as_deref().is_none_or(str::is_empty) {
        return bad("names no material");
    }
    if !w.speed_m_s.is_some_and(|v| v.is_finite() && v > 0.0) {
        return bad("has no speed");
    }
    match w.row.as_str() {
        STREAM if !w.width_px.is_some_and(|n| n > 0) => bad("has no width"),
        STREAM if w.width_max_px.is_some_and(|m| Some(m) < w.width_px) => bad("is narrower at its widest than its width"),
        BLOB if !w.blob_kg.is_some_and(|m| m.is_finite() && m > 0.0) => bad("has no mass"),
        _ => Ok(()),
    }
}

pub fn builtin(guns: &[Gun]) -> Result<Vec<Host>, String> {
    parse(MOUNTS_TOML, guns)
}

/// What host kind `kind` carries at world scale `k`, as JSON for its controller: per weapon its name, row, the gun
/// row's index (-1 for the beam and matter), rate a second held (0 for the beam and a stream, which are held on),
/// magazine, reload, the row's label at this scale, pellets, whether it is fused (a grenade's charge, which the page's
/// slider sets); and its kind (gun, laser, stream, blob), slot in the loadout, its muzzle speed at this scale m/s
/// (a gun row's own, a matter row's from mounts.toml, 0 for the beam), and a matter row's material, width px and mass
/// at this scale kg (0 for none).
pub fn json(hosts: &[Host], guns: &[Gun], kind: &str, k: f32) -> String {
    let Some(h) = hosts.iter().find(|h| h.kind.eq_ignore_ascii_case(kind)) else { return "[]".into() };
    let rows: Vec<String> = h
        .weapon
        .iter()
        .enumerate()
        .map(|(slot, w)| {
            let i = if w.row == LASER || w.is_matter() { None } else { guns::index(guns, &w.row) };
            let g = i.map(|i| &guns[i]);
            let kind = if w.is_matter() { w.row.as_str() } else if w.row == LASER { LASER } else { "gun" };
            let label = match g {
                Some(g) => g.label.replace('"', "'"),
                None if w.is_matter() => format!("{} {}", w.material.as_deref().unwrap_or(""), w.row).replace('"', "'"),
                None => String::new(),
            };
            format!(
                r#"{{"name":"{}","row":"{}","index":{},"rate":{},"magazine":{},"reload_s":{},"label":"{}","pellets":{},"fused":{},"kind":"{}","slot":{},"material":"{}","speed_m_s":{},"width_px":{},"blob_kg":{}}}"#,
                w.name.replace('"', "'"),
                w.row,
                i.map_or(-1, |i| i as i64),
                g.map_or(0.0, |g| g.rate_hz),
                w.magazine,
                w.reload_s,
                label,
                g.map_or(1, |g| g.pellets),
                g.is_some_and(|g| g.fuse_s.is_some()),
                kind,
                slot,
                w.material.as_deref().unwrap_or("").replace('"', "'"),
                g.map_or(w.speed_at(k), |g| g.speed_m_s),
                w.width_px.unwrap_or(0),
                w.blob_kg_at(k),
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// Gun row `g` fired at `power` (pixel-game-4#266), a share of its muzzle speed from `POWER_MIN` to 1, like a smaller
/// propellant charge: the speed times the power and the propellant, whose gas is the muzzle blast, times its square,
/// going as the energy. A GAME CHOICE. At 1 the row itself.
pub fn powered(g: &Gun, power: f32) -> Gun {
    let p = clamp_power(power);
    let mut g = g.clone();
    if p < 1.0 {
        g.speed_m_s *= p;
        g.propellant_g *= p * p;
    }
    g
}

/// `power` within `POWER_MIN` and 1; not a number, 1.
pub fn clamp_power(power: f32) -> f32 {
    if power.is_nan() { 1.0 } else { power.clamp(POWER_MIN, 1.0) }
}

/// Host `host`'s gun takes back `p_ns`, the momentum of matter it fired (`STREAM`, `BLOB`). The matter is a slice one
/// pixel deep, as the host's bodies are (their mass is the vehicle's times its share), so the gun takes -p itself, not
/// the share of it a round's whole momentum gives (`Bodies::recoil_ns`). False with no such host or gun.
pub fn recoil_matter(bodies: &mut Bodies, host: u32, p_ns: [f64; 2]) -> bool {
    let Some(share) = bodies.vehicles().iter().find(|v| v.id == host).map(|v| v.share).filter(|&s| s > 0.0) else { return false };
    bodies.recoil_ns(host, [(p_ns[0] / share) as f32, (p_ns[1] / share) as f32])
}

impl Play {
    /// A shot of gun row `row` at `power` (`powered`) from host `host`'s muzzle along its bore, with `s` the pixel's
    /// size, m: the game flies it as any shot, and the host's gun takes back the momentum every round and grenade of
    /// it carried. Returns the shot's Σ m s, N s, as `fire` does, or 0 with no muzzle or no such row.
    pub fn host_fire(&mut self, bodies: &mut Bodies, s: f32, host: u32, row: usize, power: f32) -> f32 {
        let Some((at, dir, _)) = bodies.muzzle(host) else { return 0.0 };
        if row >= self.guns.len() {
            return 0.0;
        }
        let (nr, nn) = (self.flight.rounds.len(), self.flight.nades.len());
        let (x, y, aim) = (at[0] / s, at[1] / s, dir[1].atan2(dir[0]));
        let j = if clamp_power(power) < 1.0 {
            let g = powered(&self.guns[row], power);
            self.flight.fire(row, &g, (x, y), aim, &mut self.draws)
        } else {
            self.fire(row, x, y, aim)
        };
        let mut p = [0.0f32; 2];
        for r in &mut self.flight.rounds[nr..] {
            p = [p[0] + r.mass_kg * r.v[0], p[1] + r.mass_kg * r.v[1]];
            r.host = Some(host);
        }
        for n in &self.flight.nades[nn..] {
            let m = self.guns[n.gun].mass_kg;
            p = [p[0] + m * n.v[0], p[1] + m * n.v[1]];
        }
        bodies.recoil_ns(host, p);
        j
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::units;
    use jp_bodies::{MBT, TURRET};
    use jp_materials::{Settings, Table};

    #[test]
    fn the_builtin_mounts_load_and_name_real_rows() {
        let g = guns::builtin().unwrap();
        let h = builtin(&g).unwrap();
        let kinds: Vec<&str> = h.iter().map(|h| h.kind.as_str()).collect();
        assert_eq!(kinds, ["tank", "turret", "range", "figure"]);
        let tank: Vec<&str> = h[0].weapon.iter().map(|w| w.row.as_str()).collect();
        assert_eq!(tank, ["rifle", "coax", "micromissile", STREAM, BLOB]);
        assert!(h[0].weapon[0].magazine == 1 && h[0].weapon[0].reload_s == 3.0);
        // Every row the cursor tool fired is firable from some host.
        for row in ["rifle", "pistol", "shotgun", "laser", "launcher", "rpg"] {
            assert!(h.iter().any(|h| h.weapon.iter().any(|w| w.row == row)), "{row} on no host");
        }
        assert!(json(&h, &g, "Tank", 1.0).starts_with(r#"[{"name":"main gun","row":"rifle","index":0,"rate":13,"magazine":1,"reload_s":3"#));
        assert!(parse("[[host]]\nkind='x'\nsource=''\n[[host.weapon]]\nname='a'\nrow='nope'\nmagazine=0\nreload_s=0\nsource=''", &g).is_err());
        let blob = "[[host]]\nkind='x'\nsource=''\n[[host.weapon]]\nname='a'\nrow='blob'\nmagazine=0\nreload_s=0\nsource=''\nmaterial='water'\nspeed_m_s=5";
        assert!(parse(blob, &g).is_err(), "a blob with no mass");
        assert!(parse(&format!("{blob}\nblob_kg=1"), &g).is_ok());
        // Every vehicle carries a stream and a blob (a figure's hand holds guns only); their rows' speed and mass go
        // by the laws at x10.
        for host in h.iter().filter(|h| h.kind != "figure") {
            assert!(host.weapon.iter().any(|w| w.row == STREAM) && host.weapon.iter().any(|w| w.row == BLOB), "{}", host.kind);
        }
        let j = json(&h, &g, "tank", 10.0);
        let w = &h[0].weapon[4];
        assert!(j.contains(&format!(r#""kind":"blob","slot":4,"material":"{}","speed_m_s":{}"#, w.material.as_deref().unwrap(), w.speed_at(10.0))), "{j}");
        assert!((w.blob_kg_at(10.0) - 1000.0 * w.blob_kg.unwrap()).abs() < 1e-3 * w.blob_kg_at(10.0));
    }

    /// Power scales a row's muzzle speed and leaves everything else of it; 1, or not a number, is the row itself.
    #[test]
    fn power_scales_the_muzzle_speed_alone() {
        let g = guns::builtin().unwrap();
        let rifle = &g[guns::index(&g, "rifle").unwrap()];
        let half = powered(rifle, 0.5);
        assert_eq!(half.speed_m_s, 0.5 * rifle.speed_m_s);
        assert_eq!(half.propellant_g, 0.25 * rifle.propellant_g);
        assert_eq!((half.mass_kg, half.pellets, half.spread_rad), (rifle.mass_kg, rifle.pellets, rifle.spread_rad));
        assert_eq!(powered(rifle, 1.0).speed_m_s, rifle.speed_m_s);
        assert_eq!(powered(rifle, f32::NAN).speed_m_s, rifle.speed_m_s);
        assert_eq!(powered(rifle, 0.0).speed_m_s, POWER_MIN * rifle.speed_m_s);
    }

    /// Matter fired from a host: the host's parts change their momentum by exactly minus what the matter carried (a
    /// slice, as the bodies are), to 1e-3, for the tank and the turret, any direction.
    #[test]
    fn a_host_takes_back_exactly_the_matter_it_fires() {
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.15, 0.15, 0.0);
        let w = jp_world::World::default();
        for p in [[3.0f64, 1.5], [-0.4, 2.2], [12.0, -0.3]] {
            let mut b = Bodies::default();
            let tank = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
            let turret = b.add_turret(&table, &settings, TURRET.at_scale(10.0), 60.0, 3.0, -1.0).unwrap();
            b.step(&w, &table, &settings, 1.0 / 60.0);
            for host in [tank, turret] {
                let ids: Vec<u32> = {
                    let v = b.vehicles().iter().find(|v| v.id == host).unwrap();
                    std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun).collect()
                };
                let host_p = |b: &Bodies| {
                    b.iter()
                        .filter(|(x, _)| ids.contains(&x.id))
                        .fold([0.0; 2], |q, (x, pose)| [q[0] + x.mass.mass_kg * f64::from(pose.vx_m_s), q[1] + x.mass.mass_kg * f64::from(pose.vy_m_s)])
                };
                let before = host_p(&b);
                assert!(recoil_matter(&mut b, host, p));
                let after = host_p(&b);
                let mag = p[0].hypot(p[1]);
                for a in 0..2 {
                    let d = after[a] - before[a] + p[a];
                    assert!(d.abs() <= 1e-3 * mag, "host {host} axis {a}: off by {d} of {mag} N s");
                }
            }
        }
        assert!(!recoil_matter(&mut Bodies::default(), 7, [1.0, 0.0]));
    }

    fn momentum(b: &Bodies) -> [f64; 2] {
        b.iter().fold([0.0; 2], |p, (body, pose)| {
            let m = body.mass.mass_kg;
            [p[0] + m * f64::from(pose.vx_m_s), p[1] + m * f64::from(pose.vy_m_s)]
        })
    }

    /// Every weapon of every host at x10, fired with no gravity and nothing under them: each host's parts change their
    /// momentum by exactly the slice's share of what the shot carried, the other host's not at all; each round carries
    /// its own mass in units and the source count is their sum; and the momentum is held through the steps after.
    #[test]
    fn a_host_takes_back_exactly_what_it_fires_and_its_neighbour_nothing() {
        let table = Table::builtin().unwrap();
        let mut settings = Settings::builtin().unwrap();
        (settings.pixel_size_m, settings.play_pixel_m, settings.gravity_m_s2) = (0.15, 0.15, 0.0);
        let s = settings.pixel_size_m;
        let mut play = Play::new(1).unwrap();
        play.at_scale(10.0).unwrap();
        let w = jp_world::World::default();
        let dt = 1.0 / 60.0;
        // Each weapon fires from hosts at rest (ADR 0107): a 58 g micromissile burst from a turret already carrying the
        // momentum of the rows before it sits under the f32 floor of the stand's velocity, not the law's error.
        let fresh = || {
            let mut b = Bodies::default();
            let tank = b.add_tank(&table, &settings, MBT, 20.0, 3.0, 1.0).unwrap();
            let turret = b.add_turret(&table, &settings, TURRET.at_scale(10.0), 60.0, 3.0, -1.0).unwrap();
            b.step(&w, &table, &settings, dt);
            (b, tank, turret)
        };
        let (mut b, tank, turret) = fresh();
        let parts = |b: &Bodies, host: u32| -> Vec<u32> {
            let v = b.vehicles().iter().find(|v| v.id == host).unwrap();
            std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun).collect()
        };
        let host_p = |b: &Bodies, host: u32| -> [f64; 2] {
            let ids = parts(b, host);
            b.iter()
                .filter(|(x, _)| ids.contains(&x.id))
                .fold([0.0; 2], |p, (x, pose)| [p[0] + x.mass.mass_kg * f64::from(pose.vx_m_s), p[1] + x.mass.mass_kg * f64::from(pose.vy_m_s)])
        };
        for (host, kind) in [(tank, "tank"), (turret, "turret")] {
            let other = if host == tank { turret } else { tank };
            let share = b.vehicles().iter().find(|v| v.id == host).unwrap().share;
            for wpn in play.hosts.iter().find(|h| h.kind == kind).unwrap().weapon.clone() {
                if wpn.row == LASER || wpn.is_matter() {
                    continue;
                }
                let row = guns::index(&play.guns, &wpn.row).unwrap();
                b = fresh().0;
                let (before, other_before) = (host_p(&b, host), host_p(&b, other));
                let (nr, nn, src) = (play.flight.rounds.len(), play.flight.nades.len(), play.flight.source_units);
                let j = play.host_fire(&mut b, s, host, row, 1.0);
                assert!(j > 0.0, "{kind} {} fired nothing", wpn.name);
                let mut shot = [0.0f64; 2];
                let mut units_sum = 0u64;
                for r in &play.flight.rounds[nr..] {
                    assert_eq!(r.mass_units, units(r.mass_kg));
                    units_sum += r.mass_units;
                    shot = [shot[0] + f64::from(r.mass_kg * r.v[0]), shot[1] + f64::from(r.mass_kg * r.v[1])];
                }
                for n in &play.flight.nades[nn..] {
                    units_sum += n.initial_units;
                    let m = play.guns[n.gun].mass_kg;
                    shot = [shot[0] + f64::from(m * n.v[0]), shot[1] + f64::from(m * n.v[1])];
                }
                assert_eq!(play.flight.source_units - src, units_sum, "{kind} {} source units", wpn.name);
                let (after, other_after) = (host_p(&b, host), host_p(&b, other));
                let mag = shot[0].hypot(shot[1]) * share;
                for a in 0..2 {
                    let d = after[a] - before[a] + share * shot[a];
                    assert!(d.abs() <= 1e-4 * mag, "{kind} {}: axis {a} off by {d} of {mag} N s", wpn.name);
                    assert_eq!(other_after[a], other_before[a], "{kind} {} moved the other host", wpn.name);
                }
                // The steps after hold the host's and the shot's total, the joints inside it trading momentum only. The
                // turret's stand is bolted to the ground, which takes what the joint passes it, so only the tank holds it.
                if kind == "turret" {
                    continue;
                }
                let held = momentum(&b);
                for _ in 0..10 {
                    b.step(&w, &table, &settings, dt);
                }
                let now = momentum(&b);
                let scale = held[0].hypot(held[1]).max(mag);
                assert!((now[0] - held[0]).hypot(now[1] - held[1]) <= 1e-3 * scale, "{kind} {}: {held:?} then {now:?}", wpn.name);
            }
        }
    }
}
