//! Everything in flight, in one owner (pixel-game-4#19): rounds, the fragments a grenade bursts into, which fly as
//! rounds, and the grenades themselves. One step is one engine tick (#17).

use crate::blast::{Blast, detonate};
use crate::heave::Heave;
use crate::impact::{CD_SOLID, Impacts, Strike, Wet, poncelet_depth_m, strike_wet};
use crate::rocket::{boost, burn, exhaust};
use crate::{Charge, Draws, Gun, Kind, Matter, cell};

/// Each pellet's muzzle speed varies uniformly by this share of the gun's, in all.
const SPEED_JITTER: f32 = 0.04;
/// A round whose path turns by more than this in one step has ricocheted, rad.
const RICOCHET_TURN_RAD: f32 = 0.35;
/// A round slower than this is spent, m/s: it no longer breaks anything the game shows.
const ROUND_SPENT_M_S: f32 = crate::impact::SPENT_M_S;
/// Longest a round flies, s.
const ROUND_LIFE_S: f32 = 2.0;
/// Share of its speed along the ground a grenade keeps on landing.
const NADE_ROLL: f32 = 0.8;
/// Most steps a grenade's tick is marched in: half a pixel each, enough for 300 m/s at 60 Hz and 1.5 cm a pixel.
const NADE_STEPS_MAX: usize = 1024;
/// Most half-pixel steps a seated grenade is pushed on into what it struck: 1.9 m at 1.5 cm a pixel.
const EMBED_STEPS_MAX: usize = 256;
/// A grenade's marker smoke is laid as puffs at most this far apart along its path, px, and at most this many a step.
const TRAIL_PUFF_PX: f32 = 8.0;
const TRAIL_PUFFS_MAX: usize = 16;
/// Fragments leave evenly round the circle, each turned by a draw of up to this, rad.
const FRAG_JITTER_RAD: f32 = 0.1;
/// Round ids: a shot's pellets are `shot * PER_SHOT + pellet`; a burst's fragments `-(burst * PER_BURST + k + 1)`.
const PER_SHOT: i64 = 16;
const PER_BURST: i64 = 64;

#[derive(Clone, Debug)]
pub struct Round {
    pub id: i64,
    /// World pixels, y up.
    pub x: f32,
    pub y: f32,
    /// The real round's velocity, m/s; it flies at this over `slow`.
    pub v: [f32; 2],
    /// Its gun's slowdown (a game choice, the row's `slow`): 1 for a fragment.
    pub slow: f32,
    pub mass_kg: f32,
    /// Calibre, m.
    pub diameter_m: f32,
    pub age_s: f32,
    /// How far it has gone in liquid, for tumbling.
    pub wet: Wet,
}

#[derive(Clone, Debug)]
pub struct Nade {
    pub x: f32,
    pub y: f32,
    /// The real grenade's velocity, m/s; it flies at this over its gun's `slow`.
    pub v: [f32; 2],
    pub fuse_s: f32,
    /// The gun it came from, for its fragments.
    pub gun: usize,
    /// The fuse is running (from the shot, or from the first touch for a gun whose fuse starts on contact).
    pub armed: bool,
    /// Seated in what it struck: it moves no more.
    pub stuck: bool,
    /// Since it was fired, s, on its own clock (the game's over the gun's `slow`): a rocket's motor runs on it.
    pub age_s: f32,
    /// How far it went on into what it struck once seated, m.
    pub embed_m: f32,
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
}

impl Flight {
    /// Nothing in flight; the shot and burst counts run on, so ids stay unique.
    pub fn clear(&mut self) {
        self.bubbles = crate::bubbles::Bubbles::default();
        self.rounds.clear();
        self.nades.clear();
        self.muzzles.clear();
        self.boosts.clear();
        self.heaves.clear();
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
            impulse += g.mass_kg * s;
            let v = [a.cos() * s, a.sin() * s];
            match g.fuse_s {
                Some(fuse_s) => self.nades.push(Nade { x, y, v, fuse_s, gun, armed: !g.fuse_on_contact, stuck: false, age_s: 0.0, embed_m: 0.0 }),
                None => self.rounds.push(Round {
                    id: self.shots * PER_SHOT + i64::from(p),
                    x,
                    y,
                    v,
                    slow: g.slow,
                    mass_kg: g.mass_kg,
                    diameter_m: g.diameter_mm * 1e-3,
                    age_s: 0.0,
                    wet: Wet::default(),
                }),
            }
        }
        impulse
    }

    /// A grenade of gun `gun` at (x, y) moving at `v` with `fuse_s` to go.
    pub fn lob(&mut self, gun: usize, (x, y): (f32, f32), v: [f32; 2], fuse_s: f32) {
        self.nades.push(Nade { x, y, v, fuse_s, gun, armed: true, stuck: false, age_s: 0.0, embed_m: 0.0 });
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
        for r in &mut self.rounds {
            // Slowed by `slow` (a game choice), it flies at v / slow and that falls at g; it carries the real speed v
            // through the march, over the tick's path, so what it does to the matter is the real round's.
            r.v[1] -= r.slow * g * dt;
            r.age_s += dt;
            let (from, v0) = ([r.x, r.y], r.v);
            let s0 = v0[0].hypot(v0[1]);
            let st = strike_wet(m, im, draws, (r.x, r.y), r.v, r.mass_kg, r.diameter_m, dt / r.slow, &mut r.wet);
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
        self.rounds.retain(|_| {
            let keep = !matches!(out[i], Flown::Round { done: true, .. });
            i += 1;
            keep
        });
        let mut burst = Vec::new();
        for (k, n) in self.nades.iter_mut().enumerate() {
            if let Some(gun) = guns.get(n.gun) {
                let from = [n.x, n.y];
                let puffs = nade_step(m, n, gun, g, dt);
                self.bubbles.trail(m, from, [n.x, n.y], gun.diameter_mm * 0.001);
                if !puffs.is_empty() {
                    out.push(Flown::Exhaust { puffs });
                }
            }
            if n.fuse_s <= 0.0 {
                burst.push(k);
            }
        }
        for &k in &burst {
            let n = self.nades[k].clone();
            if let Some(gun) = guns.get(n.gun) {
                for f in 0..gun.frags {
                    let a = (f as f32 / gun.frags as f32) * std::f32::consts::TAU + draws.unit() * FRAG_JITTER_RAD;
                    let v = [a.cos() * gun.frag_speed_m_s, a.sin() * gun.frag_speed_m_s];
                    let id = -(self.bursts * PER_BURST + i64::from(f) + 1);
                    self.rounds.push(Round {
                        id,
                        x: n.x,
                        y: n.y,
                        v,
                        slow: 1.0,
                        mass_kg: gun.frag_mass_kg,
                        diameter_m: gun.frag_diameter_mm * 1e-3,
                        age_s: 0.0,
                        wet: Wet::default(),
                    });
                }
            }
            let w_kg = guns.get(n.gun).map_or(0.0, |gun| if gun.charge_g > 0.0 { charge.g.unwrap_or(gun.charge_g) } else { 0.0 }) * 1e-3;
            let blast = if w_kg > 0.0 {
                let (blast, mut heave) = detonate(m, charge.row, (n.x, n.y), w_kg, dt);
                if !heave.step(m) {
                    self.heaves.push(heave);
                }
                blast
            } else {
                Blast::default()
            };
            out.push(Flown::Blast { at: [n.x, n.y], blast });
            self.bursts += 1;
        }
        let mut k = 0;
        self.nades.retain(|_| {
            let keep = !burst.contains(&k);
            k += 1;
            keep
        });
        out
    }
}

/// One step of a grenade: under gravity; on what it strikes, it seats there if its Poncelet depth passes the gun's
/// `embed_share` of its diameter, else bounces by the struck material's restitution and rolls; the fuse runs once
/// armed, which a gun whose fuse starts on contact is by its first touch. A gun with an impact fuze seats on whatever it
/// strikes. A rocket's motor pushes it along its path first; what its exhaust put into the air comes back as puffs.
/// Slowed by the gun's `slow` (a game choice), `n.v` is the real grenade's velocity and it flies at `n.v / slow`, which
/// falls at g: its motor burns and its path is marched on its own clock, `dt / slow`, so the motor's push, the smoke a
/// metre and the strike (seat depth, bounce) are the real grenade's; the fuse runs on the game's.
fn nade_step<M: Matter>(m: &M, n: &mut Nade, gun: &Gun, g: f32, dt_game: f32) -> Vec<[f32; 5]> {
    if n.armed {
        n.fuse_s -= dt_game;
    }
    if n.stuck {
        return Vec::new();
    }
    let dt = dt_game / gun.slow;
    let px_m = m.pixel_m();
    let from = [n.x, n.y];
    let speed = n.v[0].hypot(n.v[1]);
    let fired = gun.motor.as_ref().map(|mo| (mo, burn(mo, gun.mass_kg, n.age_s, speed, dt)));
    if let Some((_, b)) = fired
        && b.dv > 0.0
        && speed > 0.0
    {
        let k = (speed + b.dv) / speed;
        n.v = [n.v[0] * k, n.v[1] * k];
    }
    let mass_kg = gun.mass_kg - gun.motor.as_ref().map_or(0.0, |mo| mo.burnt_kg(n.age_s + dt));
    // A motor that holds the rocket's weight (a game choice, the row's `holds_weight`) keeps it on its line while it burns.
    if !gun.motor.as_ref().is_some_and(|mo| mo.holds_weight && mo.burning(n.age_s)) {
        n.v[1] -= gun.slow * g * dt_game;
    }
    n.age_s += dt;
    let (nx, ny) = (n.x + n.v[0] * dt / px_m, n.y + n.v[1] * dt / px_m);
    let hit = |x: f32, y: f32| {
        let c = cell(m, x.floor() as i32, y.floor() as i32);
        c.kind.solid().then_some(c)
    };
    let d = gun.diameter_mm * 1e-3;
    let area = std::f32::consts::FRAC_PI_4 * d * d;
    // How it meets a pixel at normal speed `vn`: seated, or the share of `vn` it keeps reversed.
    let meet = |c: crate::Cell, vn: f32| -> Option<f32> {
        let p = m.props(c.material)?;
        let depth = poncelet_depth_m(vn.abs(), mass_kg, area, p.density_kg_m3, p.impact_pa, CD_SOLID);
        if gun.impact_fuze || gun.embed_share > 0.0 && p.impact_pa > 0.0 && depth >= gun.embed_share * d {
            None
        } else {
            Some(if c.kind == Kind::Grains { 0.0 } else { p.restitution.clamp(0.0, 1.0) })
        }
    };
    // Seated, it goes on into what it struck by its Poncelet depth at its whole speed along its path, so it sits
    // deeper the harder it hit, and stops short of coming out of the far side.
    let seat_in = |n: &mut Nade, c: crate::Cell, x: f32, y: f32| {
        let sp = n.v[0].hypot(n.v[1]);
        let depth = if gun.impact_fuze {
            0.0
        } else {
            m.props(c.material).map_or(0.0, |p| poncelet_depth_m(sp, mass_kg, area, p.density_kg_m3, p.impact_pa, CD_SOLID))
        };
        let u = if sp > 0.0 { [n.v[0] / sp, n.v[1] / sp] } else { [0.0, 0.0] };
        let (mut ex, mut ey) = (x, y);
        let steps = ((depth / px_m * 2.0).floor().max(0.0) as usize).min(EMBED_STEPS_MAX);
        for _ in 0..steps {
            let (qx, qy) = (ex + 0.5 * u[0], ey + 0.5 * u[1]);
            if hit(qx, qy).is_none() {
                break;
            }
            (ex, ey) = (qx, qy);
        }
        n.embed_m = ((ex - x).hypot(ey - y)) * px_m;
        seat(n, ex, ey);
    };
    // Marched in steps of at most half a pixel, so a fast grenade cannot step over a pixel of ground.
    let (dx, dy) = (nx - n.x, ny - n.y);
    let steps = ((dx.abs().max(dy.abs()) * 2.0).ceil() as usize).clamp(1, NADE_STEPS_MAX);
    let mut touched = false;
    for _ in 0..steps {
        let (sx, sy) = (n.v[0] * dt / px_m / steps as f32, n.v[1] * dt / px_m / steps as f32);
        if let Some(c) = hit(n.x + sx, n.y) {
            touched = true;
            match meet(c, n.v[0]) {
                None => seat_in(n, c, n.x + sx, n.y),
                Some(e) => n.v[0] *= -e,
            }
        } else {
            n.x += sx;
        }
        if n.stuck {
            break;
        }
        if let Some(c) = hit(n.x, n.y + sy) {
            touched = true;
            match meet(c, n.v[1]) {
                None => seat_in(n, c, n.x, n.y + sy),
                Some(e) => {
                    n.v[1] *= -e;
                    n.v[0] *= NADE_ROLL;
                }
            }
        } else {
            n.y += sy;
        }
        if n.stuck {
            break;
        }
    }
    if touched && !n.armed {
        n.armed = true;
    }
    let mut puffs = fired.map_or(Vec::new(), |(mo, b)| exhaust(mo, b, from, [n.x, n.y], px_m));
    puffs.extend(trail(gun, from, [n.x, n.y], px_m));
    puffs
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

fn seat(n: &mut Nade, x: f32, y: f32) {
    (n.x, n.y, n.v, n.stuck) = (x, y, [0.0, 0.0], true);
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
