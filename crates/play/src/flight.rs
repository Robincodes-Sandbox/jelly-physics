//! Everything in flight, in one owner (pixel-game-4#19): rounds, the fragments a grenade bursts into, which fly as
//! rounds, and the grenades themselves. One step is one engine tick (#17).

use crate::impact::{Impacts, Strike, Wet, strike_wet};
use crate::{Draws, Gun, Matter, cell};

/// Each pellet's muzzle speed varies uniformly by this share of the gun's, in all.
const SPEED_JITTER: f32 = 0.04;
/// A round whose path turns by more than this in one step has ricocheted, rad.
const RICOCHET_TURN_RAD: f32 = 0.35;
/// A round slower than this is spent, m/s: it no longer breaks anything the game shows.
const ROUND_SPENT_M_S: f32 = crate::impact::SPENT_M_S;
/// Longest a round flies, s.
const ROUND_LIFE_S: f32 = 2.0;
/// Share of its speed a grenade keeps off a surface, reversed, and of its speed along the ground on landing.
const NADE_BOUNCE: f32 = 0.35;
const NADE_ROLL: f32 = 0.8;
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
    /// m/s.
    pub v: [f32; 2],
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
    pub v: [f32; 2],
    pub fuse_s: f32,
    /// The gun it came from, for its fragments.
    pub gun: usize,
}

/// What one step did, for the page to draw and record.
#[derive(Clone, Debug)]
pub enum Flown {
    /// A round's step: where it started and its speed then, the march's answer, whether it turned (a ricochet) and
    /// whether it is done: stopped, spent, out of the world or out of time.
    Round { id: i64, mass_kg: f32, from: [f32; 2], v0: f32, strike: Strike, ricochet: bool, done: bool },
    /// A grenade burst at (x, y).
    Blast { at: [f32; 2] },
    /// A shot's muzzle gas at (x, y), aimed `aim` rad from +x: what it blew loose, in the strike's events.
    Muzzle { at: [f32; 2], aim: f32, strike: Strike },
}

#[derive(Default)]
pub struct Flight {
    pub rounds: Vec<Round>,
    pub nades: Vec<Nade>,
    /// Muzzle blasts of shots fired since the last step: x, y, aim, propellant kg, muzzle speed.
    muzzles: Vec<([f32; 2], f32, f32, f32)>,
    shots: i64,
    bursts: i64,
}

impl Flight {
    /// Nothing in flight; the shot and burst counts run on, so ids stay unique.
    pub fn clear(&mut self) {
        self.rounds.clear();
        self.nades.clear();
        self.muzzles.clear();
    }

    /// A shot of `g` (index `gun`) from (x, y) aimed `aim_rad` from +x, each round drawn into the spread and its speed
    /// into the jitter. Returns the momentum it carries, N s.
    pub fn fire(&mut self, gun: usize, g: &Gun, (x, y): (f32, f32), aim_rad: f32, draws: &mut Draws) -> f32 {
        self.shots += 1;
        if g.propellant_g > 0.0 && g.fuse_s.is_none() {
            self.muzzles.push(([x, y], aim_rad, g.propellant_g * 1e-3, g.speed_m_s));
        }
        let mut impulse = 0.0;
        for p in 0..g.pellets {
            let a = aim_rad + (draws.unit() - 0.5) * 2.0 * g.spread_rad;
            let s = g.speed_m_s * (1.0 + (draws.unit() - 0.5) * SPEED_JITTER);
            impulse += g.mass_kg * s;
            let v = [a.cos() * s, a.sin() * s];
            match g.fuse_s {
                Some(fuse_s) => self.nades.push(Nade { x, y, v, fuse_s, gun }),
                None => self.rounds.push(Round {
                    id: self.shots * PER_SHOT + i64::from(p),
                    x,
                    y,
                    v,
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
        self.nades.push(Nade { x, y, v, fuse_s, gun });
    }

    /// One step of `dt` seconds: every round under gravity then marched through the matter, then every grenade, whose
    /// fragments, if it bursts, fly from the next step.
    pub fn step<M: Matter>(&mut self, m: &mut M, im: &mut Impacts, draws: &mut Draws, guns: &[Gun], dt: f32) -> Vec<Flown> {
        let mut out = Vec::new();
        let g = m.gravity_m_s2();
        let (w, h) = m.size();
        // One tick has 1024 rectangles to push with (ERASE_RECTS): shared out, so the first pellet of a charge cannot take them all.
        im.push_px = (900 / self.rounds.len().max(1)).max(40);
        for r in &mut self.rounds {
            r.v[1] -= g * dt;
            r.age_s += dt;
            let (from, v0) = ([r.x, r.y], r.v);
            let s0 = v0[0].hypot(v0[1]);
            let st = strike_wet(m, im, draws, (r.x, r.y), r.v, r.mass_kg, r.diameter_m, dt, &mut r.wet);
            let [x, y, vx, vy] = st.end;
            (r.x, r.y, r.v) = (x, y, [vx, vy]);
            let s1 = vx.hypot(vy);
            let ricochet = s1 > 0.0 && vx * v0[0] + vy * v0[1] < RICOCHET_TURN_RAD.cos() * s0 * s1;
            let done = s1 < ROUND_SPENT_M_S || x < 0.0 || x >= w as f32 || y < 0.0 || y >= h as f32 || r.age_s > ROUND_LIFE_S;
            out.push(Flown::Round { id: r.id, mass_kg: r.mass_kg, from, v0: s0, strike: st, ricochet, done });
        }
        // The gas after the rounds have bored their lines, so it cannot open the way ahead of them.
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
        let px_m = m.pixel_m();
        let solid = |m: &M, x: f32, y: f32| cell(m, x.floor() as i32, y.floor() as i32).kind.solid();
        let mut burst = Vec::new();
        for (k, n) in self.nades.iter_mut().enumerate() {
            n.fuse_s -= dt;
            n.v[1] -= g * dt;
            let (nx, ny) = (n.x + n.v[0] * dt / px_m, n.y + n.v[1] * dt / px_m);
            if solid(m, nx, n.y) {
                n.v[0] *= -NADE_BOUNCE;
            } else {
                n.x = nx;
            }
            if solid(m, n.x, ny) {
                n.v[1] *= -NADE_BOUNCE;
                n.v[0] *= NADE_ROLL;
            } else {
                n.y = ny;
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
                        mass_kg: gun.frag_mass_kg,
                        diameter_m: gun.frag_diameter_mm * 1e-3,
                        age_s: 0.0,
                        wet: Wet::default(),
                    });
                }
            }
            out.push(Flown::Blast { at: [n.x, n.y] });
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
