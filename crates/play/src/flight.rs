//! Everything in flight, in one owner (pixel-game-4#19): rounds, the fragments a grenade bursts into, which fly as
//! rounds, and the grenades themselves. One step is one engine tick (#17).

use crate::blast::Blast;
use crate::heave::Heave;
use crate::impact::{Impacts, Strike, Wet, strike_wet};
use crate::rocket::boost;
use crate::{Charge, Draws, Gun, Matter};

#[path = "flight_burst.rs"]
mod burst;

/// Each pellet's muzzle speed varies uniformly by this share of the gun's, in all.
const SPEED_JITTER: f32 = 0.04;
/// A round whose path turns by more than this in one step has ricocheted, rad.
const RICOCHET_TURN_RAD: f32 = 0.35;
/// A round slower than this is spent, m/s: it no longer breaks anything the game shows.
const ROUND_SPENT_M_S: f32 = crate::impact::SPENT_M_S;
/// Longest a round flies, s.
const ROUND_LIFE_S: f32 = 2.0;
/// A grenade's marker smoke is laid as puffs at most this far apart along its path, px, and at most this many a step.
const TRAIL_PUFF_PX: f32 = 8.0;
const TRAIL_PUFFS_MAX: usize = 16;
/// Fragments leave evenly round the circle, each turned by a draw of up to this, rad.
const FRAG_JITTER_RAD: f32 = 0.1;
/// Round ids: a shot's pellets are `shot * PER_SHOT + pellet`; a burst's fragments `-(burst * PER_BURST + k + 1)`; a
/// piece a bore threw (ADR 0118) `THROWN_ID - k`, below any burst's.
const PER_SHOT: i64 = 16;
const PER_BURST: i64 = 64;
const THROWN_ID: i64 = -(1 << 48);
pub const ROUNDS_MAX: usize = 4096;

pub(crate) fn units(kg: f32) -> u64 {
    (f64::from(kg) / jp_bodies::KG_PER_UNIT).round() as u64
}

#[derive(Clone, Debug)]
pub struct Round {
    pub mass_units: u64,
    pub id: i64,
    /// World pixels, y up.
    pub x: f32,
    pub y: f32,
    /// Velocity, m/s.
    pub v: [f32; 2],
    pub mass_kg: f32,
    /// Calibre, m.
    pub diameter_m: f32,
    pub age_s: f32,
    /// How far it has gone in liquid, for tumbling.
    pub wet: Wet,
    /// The host that fired it, whose bodies it passes until it has once been clear of them (pixel-game-4#248).
    pub host: Option<u32>,
    /// The driven bodies (a character's puppet) it has knocked, which take nothing more from it: the world takes what
    /// it loses to them after (pixel-game-4#316, hits.rs `meet`). Empty until it meets one.
    pub knocked: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Nade {
    pub initial_units: u64,
    pub id: u64,
    pub object: Option<crate::object::Projectile>,
    pub x: f32,
    pub y: f32,
    /// Velocity, m/s.
    pub v: [f32; 2],
    pub fuse_s: f32,
    /// The gun it came from, for its fragments.
    pub gun: usize,
    /// The fuse is running (from the shot, or from the first touch for a gun whose fuse starts on contact).
    pub armed: bool,
    /// Seated in what it struck: it moves no more.
    pub stuck: bool,
    /// Since it was fired, s: a rocket's motor runs on it.
    pub age_s: f32,
}

/// What one step did, for the page to draw and record.
#[derive(Clone, Debug)]
pub enum Flown {
    /// A round's step: where it started and its speed then, the march's answer, whether it turned (a ricochet) and
    /// whether it is done: stopped, spent, out of the world or out of time.
    Round { id: i64, mass_kg: f32, from: [f32; 2], v0: f32, strike: Strike, ricochet: bool, done: bool },
    /// A grenade burst at (x, y), and what its charge did.
    Blast { at: [f32; 2], blast: Blast },
    /// A shot's muzzle gas at (x, y), aimed `aim` rad from +x: what it blew loose, in the strike's events.
    Muzzle { at: [f32; 2], aim: f32, strike: Strike },
    /// A rocket motor's exhaust this step, as puffs for the air: x, y world pixels, radius m, soot kg, heat J.
    Exhaust { puffs: Vec<[f32; 5]> },
}

#[derive(Default)]
pub struct Flight {
    pub bubbles: crate::bubbles::Bubbles,
    pub rounds: Vec<Round>,
    pub nades: Vec<Nade>,
    /// Muzzle blasts of shots fired since the last step: x, y, aim, propellant kg, muzzle speed.
    muzzles: Vec<([f32; 2], f32, f32, f32)>,
    /// Rockets fired since the last step, for their boosters' gas: gun, x, y, aim.
    boosts: Vec<(usize, [f32; 2], f32)>,
    /// Craters still growing (pixel-game-4#89).
    pub heaves: Vec<Heave>,
    shots: i64,
    bursts: i64,
    pub refused_objects: u32,
    pub retired_units: u64,
    pub burst_units: u64,
    pub exhaust_units: u64,
    pub object_samples: Vec<crate::object::Sample>,
    pub source_units: u64,
    pub round_retired_units: u64,
    /// Rounds' matter left in the bodies they stopped in (pixel-game-4#262): the bodies own it now, the flight books it.
    pub lodged_units: u64,
    /// The burst's matter outside the explicitly followed in-plane fragments (3D/outflow account).
    pub burst_outflow_units: u64,
    pub refused_rounds: u32,
    /// Matter of the pieces bores threw out of the bodies to fly as fragments (ADR 0118), booked in `source_units`
    /// too: what came into the flight.
    pub thrown_units: u64,
    thrown: i64,
}

impl Flight {
    /// Nothing in flight; the shot and burst counts run on, so ids stay unique.
    pub fn clear(&mut self) {
        self.retired_units += self.nades.iter().map(|n| n.object.as_ref().map_or(n.initial_units, |p| p.remaining_units)).sum::<u64>();
        self.round_retired_units += self.rounds.iter().map(|r| r.mass_units).sum::<u64>();
        self.bubbles = crate::bubbles::Bubbles::default();
        self.rounds.clear();
        self.nades.clear();
        self.muzzles.clear();
        self.boosts.clear();
        self.heaves.clear();
        self.object_samples.clear();
    }

    /// Forgets the muzzle gas and boosters of shots fired since the last step: a preview's scratch flight
    /// (`preview.rs`) flies the shot, not its gas.
    pub(crate) fn quiet(&mut self) {
        self.muzzles.clear();
        self.boosts.clear();
    }

    /// Munition matter across its active and terminal owners; blast_units is a cumulative statistic, not another owner.
    pub fn owned_units(&self) -> u64 {
        self.nades.iter().map(|n| n.object.as_ref().map_or(n.initial_units, |p| p.remaining_units)).sum::<u64>()
            + self.rounds.iter().map(|r| r.mass_units).sum::<u64>()
            + self.retired_units
            + self.round_retired_units
            + self.lodged_units
            + self.exhaust_units
            + self.burst_outflow_units
    }

    /// A shot of `g` (index `gun`) from (x, y) aimed `aim_rad` from +x, each round drawn into the spread and its speed
    /// into the jitter. Returns the momentum it carries, N s.
    pub fn fire(&mut self, gun: usize, g: &Gun, (x, y): (f32, f32), aim_rad: f32, draws: &mut Draws) -> f32 {
        self.shots += 1;
        if g.propellant_g > 0.0 && g.fuse_s.is_none() {
            self.muzzles.push(([x, y], aim_rad, g.propellant_g * 1e-3, g.speed_m_s));
        }
        if g.motor.is_some() {
            self.boosts.push((gun, [x, y], aim_rad));
        }
        let mut impulse = 0.0;
        for p in 0..g.pellets {
            let a = aim_rad + (draws.unit() - 0.5) * 2.0 * g.spread_rad;
            let s = g.speed_m_s * (1.0 + (draws.unit() - 0.5) * SPEED_JITTER);
            let v = [a.cos() * s, a.sin() * s];
            match g.fuse_s {
                Some(fuse_s) => {
                    if self.nades.len() < crate::object::OBJECTS_MAX {
                        let mass_units = g.object.as_ref().expect("fused gun row").mass_units;
                        self.source_units += mass_units;
                        impulse += g.mass_kg * s;
                        self.nades.push(Nade {
                            initial_units: mass_units,
                            id: (self.shots * PER_SHOT + i64::from(p)) as u64,
                            object: None,
                            x,
                            y,
                            v,
                            fuse_s,
                            gun,
                            armed: g.object.as_ref().is_some_and(|o| o.fuze == crate::object::Fuze::TimedLaunch),
                            stuck: false,
                            age_s: 0.0,
                        });
                    } else {
                        self.refused_objects += 1;
                    }
                }
                None => {
                    if self.rounds.len() < ROUNDS_MAX {
                        let mass_units = units(g.mass_kg);
                        self.source_units += mass_units;
                        impulse += g.mass_kg * s;
                        self.rounds.push(Round {
                            mass_units,
                            id: self.shots * PER_SHOT + i64::from(p),
                            x,
                            y,
                            v,
                            mass_kg: g.mass_kg,
                            diameter_m: g.diameter_mm * 1e-3,
                            age_s: 0.0,
                            wet: Wet::default(),
                            host: None,
                            knocked: Vec::new(),
                        });
                    } else {
                        self.refused_rounds += 1;
                    }
                }
            }
        }
        impulse
    }

    /// A grenade of gun `gun` at (x, y) moving at `v` with `fuse_s` to go.
    pub fn lob(&mut self, gun: usize, (x, y): (f32, f32), v: [f32; 2], fuse_s: f32, mass_units: u64) {
        self.shots += 1;
        if self.nades.len() < crate::object::OBJECTS_MAX {
            self.source_units += mass_units;
            self.nades.push(Nade {
                initial_units: mass_units,
                id: (self.shots * PER_SHOT) as u64,
                object: None,
                x,
                y,
                v,
                fuse_s,
                gun,
                armed: true,
                stuck: false,
                age_s: 0.0,
            });
        } else {
            self.refused_objects += 1;
        }
    }

    /// One step of `dt` seconds: every round under gravity then marched through the matter, then every grenade, whose
    /// fragments, if it bursts, fly from the next step.
    pub fn step<M: Matter>(&mut self, m: &mut M, im: &mut Impacts, draws: &mut Draws, guns: &[Gun], charge: Charge<'_>, dt: f32) -> Vec<Flown> {
        let mut out = Vec::new();
        self.bubbles.step(m, dt);
        self.heaves.retain_mut(|h| !h.step(m));
        let g = m.gravity_m_s2();
        let (w, h) = m.size();
        // One tick has 1024 rectangles to push with (ERASE_RECTS): shared out, so the first pellet of a charge cannot take them all.
        im.push_px = (900 / self.rounds.len().max(1)).max(40);
        let mut thrown = Vec::new();
        for r in &mut self.rounds {
            r.v[1] -= g * dt;
            r.age_s += dt;
            let (from, v0) = ([r.x, r.y], r.v);
            let s0 = v0[0].hypot(v0[1]);
            let mut met = Strike { end: [r.x, r.y, r.v[0], r.v[1]], ..Strike::default() };
            let st = if let Some(hit) = crate::hits::meet(m, draws, r, dt, &mut met) {
                self.lodged_units += hit.lodged;
                thrown.append(&mut met.thrown);
                met
            } else {
                strike_wet(m, im, draws, (r.x, r.y), r.v, r.mass_kg, r.diameter_m, dt, &mut r.wet)
            };
            for e in st.events.as_chunks::<6>().0.iter().filter(|e| e[0] == crate::impact::WAKE) {
                self.bubbles.trail(m, [e[1], e[2]], [e[3], e[4]], r.diameter_m);
            }
            let [x, y, vx, vy] = st.end;
            (r.x, r.y, r.v) = (x, y, [vx, vy]);
            let s1 = vx.hypot(vy);
            let ricochet = s1 > 0.0 && vx * v0[0] + vy * v0[1] < RICOCHET_TURN_RAD.cos() * s0 * s1;
            let done = s1 < ROUND_SPENT_M_S || x < 0.0 || x >= w as f32 || y < 0.0 || y >= h as f32 || r.age_s > ROUND_LIFE_S;
            out.push(Flown::Round { id: r.id, mass_kg: r.mass_kg, from, v0: s0, strike: st, ricochet, done });
        }
        // The gas after the rounds have bored their lines, so it cannot open the way ahead of them.
        let mut boosts = Vec::new();
        for (k, at, aim) in std::mem::take(&mut self.boosts) {
            if let Some((gun, mo)) = guns.get(k).and_then(|gun| gun.motor.as_ref().map(|mo| (gun, mo))) {
                boosts.extend(boost(mo, gun, (at[0], at[1]), aim, m.pixel_m()));
            }
        }
        if !boosts.is_empty() {
            out.push(Flown::Exhaust { puffs: boosts });
        }
        for (at, aim, kg, speed) in std::mem::take(&mut self.muzzles) {
            let mut st = crate::impact::muzzle_blast(m, draws, (at[0], at[1]), aim, kg, speed);
            st.events.extend_from_slice(&crate::impact::smoke(at, aim, kg, m.pixel_m()));
            out.push(Flown::Muzzle { at, aim, strike: st });
        }
        let mut i = 0;
        self.rounds.retain(|r| {
            let keep = !matches!(out[i], Flown::Round { done: true, .. });
            if !keep {
                self.round_retired_units += r.mass_units;
            }
            i += 1;
            keep
        });
        for mut f in thrown {
            (self.source_units, self.thrown_units, self.thrown) = (self.source_units + f.mass_units, self.thrown_units + f.mass_units, self.thrown + 1);
            if self.rounds.len() < ROUNDS_MAX {
                f.id = THROWN_ID - self.thrown;
                self.rounds.push(f);
            } else {
                self.refused_rounds += 1;
                self.round_retired_units += f.mass_units;
            }
        }
        self.object_samples.clear();
        let mut burst = Vec::new();
        let mut retired = Vec::new();
        for (k, n) in self.nades.iter_mut().enumerate() {
            if let Some(gun) = guns.get(n.gun) {
                let from = [n.x, n.y];
                let result = crate::object::step::step(m, im, draws, n, gun, dt);
                self.retired_units += result.refused_units;
                self.exhaust_units += result.burnt_units;
                self.refused_objects += u32::from(result.refused_units > 0);
                self.bubbles.trail(m, from, [n.x, n.y], gun.diameter_mm * 0.001);
                out.extend(result.events);
                let puffs = trail(gun, from, [n.x, n.y], m.pixel_m());
                if !puffs.is_empty() {
                    out.push(Flown::Exhaust { puffs });
                }
                if result.retired {
                    retired.push(k);
                }
            }
            if let Some(p) = &n.object {
                self.object_samples.push(crate::object::Sample::of(n, p, retired.contains(&k) || n.armed && n.fuse_s <= 0.0));
            }
            if n.armed && n.fuse_s <= 0.0 && !retired.contains(&k) {
                burst.push(k);
            }
        }
        for &k in &burst {
            out.push(self.burst_one(m, draws, guns, charge, dt, k));
        }
        for &k in &retired {
            if let Some(p) = &self.nades[k].object {
                p.retire(m);
                self.retired_units += p.remaining_units;
            }
        }
        let mut k = 0;
        self.nades.retain(|_| {
            let keep = !burst.contains(&k) && !retired.contains(&k);
            k += 1;
            keep
        });
        out
    }
}

/// The gun's marker smoke along a grenade's path this step, `from` to `to` world pixels, as puffs for the air: x, y,
/// radius m, soot kg, heat J, the row's per metre shared between them. A GAME CHOICE (`trail_soot_kg_m`): a 40 mm
/// grenade leaves no smoke; the trail is there so the round can be followed in flight.
fn trail(gun: &Gun, from: [f32; 2], to: [f32; 2], px_m: f32) -> Vec<[f32; 5]> {
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    if gun.trail_soot_kg_m <= 0.0 || len <= 0.0 || !len.is_finite() {
        return Vec::new();
    }
    let n = ((len / TRAIL_PUFF_PX).ceil() as usize).clamp(1, TRAIL_PUFFS_MAX);
    let (soot, heat) = (gun.trail_soot_kg_m * len * px_m / n as f32, gun.trail_heat_j_m * len * px_m / n as f32);
    (0..n)
        .map(|k| {
            let f = (k as f32 + 0.5) / n as f32;
            [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f, gun.trail_radius_m, soot, heat]
        })
        .collect()
}

#[cfg(test)]
mod trail_tests {
    use super::*;

    /// The grenade row's marker trail lays its soot and heat a metre at a time, whatever the step: the mass over a
    /// path is the row's per metre times the path (pixel-game-4#185).
    #[test]
    fn launcher_trail_lays_the_rows_soot_per_metre() {
        let gun = crate::guns::builtin().unwrap().into_iter().find(|g| g.name == "launcher").unwrap();
        let px_m = 0.015;
        for (from, to) in [([10.0, 10.0], [10.5, 10.2]), ([10.0, 10.0], [30.0, 40.0]), ([0.0, 0.0], [200.0, 0.0])] {
            let puffs = trail(&gun, from, to, px_m);
            let len_m = (to[0] - from[0]).hypot(to[1] - from[1]) * px_m;
            let soot: f32 = puffs.iter().map(|p| p[3]).sum();
            let heat: f32 = puffs.iter().map(|p| p[4]).sum();
            assert!((soot / len_m - gun.trail_soot_kg_m).abs() < 1e-3 * gun.trail_soot_kg_m, "soot {soot} over {len_m} m");
            assert!((heat / len_m - gun.trail_heat_j_m).abs() < 1e-3 * gun.trail_heat_j_m);
            assert!(puffs.iter().all(|p| p[2] == gun.trail_radius_m));
        }
    }
}
