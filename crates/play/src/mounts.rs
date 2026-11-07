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
            if w.row != LASER && guns::index(guns, &w.row).is_none() {
                return Err(format!("mounts.toml: {}'s {} names no gun row {}", h.kind, w.name, w.row));
            }
            if !(w.reload_s.is_finite() && w.reload_s >= 0.0) || w.magazine > 0 && w.reload_s == 0.0 {
                return Err(format!("mounts.toml: {}'s {} has a reload out of range", h.kind, w.name));
            }
        }
    }
    Ok(f.host)
}

pub fn builtin(guns: &[Gun]) -> Result<Vec<Host>, String> {
    parse(MOUNTS_TOML, guns)
}

/// What host kind `kind` carries, as JSON for its controller: per weapon its name, row, the gun row's index (-1 for
/// the beam), rate a second held (0 for the beam, which is held on), magazine, reload, the row's label at this scale,
/// pellets, and whether it is fused (a grenade's charge, which the page's slider sets).
pub fn json(hosts: &[Host], guns: &[Gun], kind: &str) -> String {
    let Some(h) = hosts.iter().find(|h| h.kind.eq_ignore_ascii_case(kind)) else { return "[]".into() };
    let rows: Vec<String> = h
        .weapon
        .iter()
        .map(|w| {
            let i = if w.row == LASER { None } else { guns::index(guns, &w.row) };
            let g = i.map(|i| &guns[i]);
            format!(
                r#"{{"name":"{}","row":"{}","index":{},"rate":{},"magazine":{},"reload_s":{},"label":"{}","pellets":{},"fused":{}}}"#,
                w.name.replace('"', "'"),
                w.row,
                i.map_or(-1, |i| i as i64),
                g.map_or(0.0, |g| g.rate_hz),
                w.magazine,
                w.reload_s,
                g.map_or(String::new(), |g| g.label.replace('"', "'")),
                g.map_or(1, |g| g.pellets),
                g.is_some_and(|g| g.fuse_s.is_some()),
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

impl Play {
    /// A shot of gun row `row` from host `host`'s muzzle along its bore, with `s` the pixel's size, m: the game flies
    /// it as any shot, and the host's gun takes back the momentum every round and grenade of it carried. Returns the
    /// shot's Σ m s, N s, as `fire` does, or 0 with no muzzle or no such row.
    pub fn host_fire(&mut self, bodies: &mut Bodies, s: f32, host: u32, row: usize) -> f32 {
        let Some((at, dir, _)) = bodies.muzzle(host) else { return 0.0 };
        if row >= self.guns.len() {
            return 0.0;
        }
        let (nr, nn) = (self.flight.rounds.len(), self.flight.nades.len());
        let j = self.fire(row, at[0] / s, at[1] / s, dir[1].atan2(dir[0]));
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
        assert_eq!(kinds, ["tank", "turret", "range"]);
        let tank: Vec<&str> = h[0].weapon.iter().map(|w| w.row.as_str()).collect();
        assert_eq!(tank, ["rifle", "coax", "micromissile"]);
        assert!(h[0].weapon[0].magazine == 1 && h[0].weapon[0].reload_s == 3.0);
        // Every row the cursor tool fired is firable from some host.
        for row in ["rifle", "pistol", "shotgun", "laser", "launcher", "rpg"] {
            assert!(h.iter().any(|h| h.weapon.iter().any(|w| w.row == row)), "{row} on no host");
        }
        assert!(json(&h, &g, "Tank").starts_with(r#"[{"name":"main gun","row":"rifle","index":0,"rate":13,"magazine":1,"reload_s":3"#));
        assert!(parse("[[host]]\nkind='x'\nsource=''\n[[host.weapon]]\nname='a'\nrow='nope'\nmagazine=0\nreload_s=0\nsource=''", &g).is_err());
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
                if wpn.row == LASER {
                    continue;
                }
                let row = guns::index(&play.guns, &wpn.row).unwrap();
                b = fresh().0;
                let (before, other_before) = (host_p(&b, host), host_p(&b, other));
                let (nr, nn, src) = (play.flight.rounds.len(), play.flight.nades.len(), play.flight.source_units);
                let j = play.host_fire(&mut b, s, host, row);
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
