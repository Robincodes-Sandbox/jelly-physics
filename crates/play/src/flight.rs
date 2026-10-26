//! Everything in flight, in one owner (pixel-game-4#19): rounds, the fragments a grenade bursts into, the grenades
//! themselves and the pixels the hand-off lifts out of the grid, all bodies marched by one law (ADR 0066). One step
//! is one engine tick (#17).

use crate::handoff::Handoff;
use crate::ledger::add;
use crate::projectile::{Body, Strike, march};
use crate::{Draws, Gun, Kind, Matter, cell};

/// Each pellet's muzzle speed varies uniformly by this share of the gun's, in all.
const SPEED_JITTER: f32 = 0.04;
/// Longest a round flies, s; what it still carries then is counted as departed.
const ROUND_LIFE_S: f32 = 2.0;
/// Fragments leave evenly round the circle, each turned by a draw of up to this, rad.
const FRAG_JITTER_RAD: f32 = 0.1;
/// Round ids: a shot's pellets are `shot * PER_SHOT + pellet`; a burst's fragments `-(burst * PER_BURST + k + 1)`;
/// lifted pixels from `LIFT_ID` up.
const PER_SHOT: i64 = 16;
const PER_BURST: i64 = 64;
const LIFT_ID: i64 = 1 << 40;
/// Furthest above where it slowed a lifted pixel looks for an open pixel to rejoin the grid in, px.
const RETURN_CLIMB_PX: i32 = 8;

#[derive(Clone, Debug)]
pub struct Nade {
    pub body: Body,
    pub fuse_s: f32,
    /// The gun it came from, for its fragments.
    pub gun: usize,
}

/// What one step did, for the page to draw and record.
#[derive(Clone, Debug)]
pub enum Flown {
    /// A body's step: where it started and its speed then, the march's answer, and whether it is done: stopped,
    /// handed to the matter, out of the world or out of time.
    Round { id: i64, mass_kg: f32, from: [f32; 2], v0: f32, strike: Strike, done: bool },
    /// A grenade burst at (x, y).
    Blast { at: [f32; 2] },
    /// A chip of broken ground joined the solver at (x, y) moving at `v`, of `material`.
    Chip { at: [f32; 2], v: [f32; 2], material: u16 },
}

#[derive(Default)]
pub struct Flight {
    pub bodies: Vec<Body>,
    pub nades: Vec<Nade>,
    shots: i64,
    bursts: i64,
    lifts: i64,
}

impl Flight {
    /// Nothing in flight; the counts run on, so ids stay unique.
    pub fn clear(&mut self) {
        self.bodies.clear();
        self.nades.clear();
    }

    /// A shot of `g` (index `gun`) from (x, y) aimed `aim_rad` from +x, each round drawn into the spread and its speed
    /// into the jitter. Returns the momentum it carries, N s.
    pub fn fire(&mut self, gun: usize, g: &Gun, (x, y): (f32, f32), aim_rad: f32, draws: &mut Draws) -> f32 {
        let Some(row) = &g.round else { return 0.0 };
        self.shots += 1;
        let mut impulse = 0.0;
        for p in 0..g.pellets {
            let a = aim_rad + (draws.unit() - 0.5) * 2.0 * g.spread_rad;
            let s = g.speed_m_s * (1.0 + (draws.unit() - 0.5) * SPEED_JITTER);
            impulse += row.mass_kg * s;
            let v = [a.cos() * s, a.sin() * s];
            let body = Body::of(row, self.shots * PER_SHOT + i64::from(p), (x, y), v);
            match g.fuse_s {
                Some(fuse_s) => self.nades.push(Nade { body: body.resting(), fuse_s, gun }),
                None => self.bodies.push(body),
            }
        }
        impulse
    }

    /// A grenade of gun `g` (index `gun`) at (x, y) moving at `v` with `fuse_s` to go.
    pub fn lob(&mut self, gun: usize, g: &Gun, (x, y): (f32, f32), v: [f32; 2], fuse_s: f32) {
        if let Some(row) = &g.round {
            self.nades.push(Nade { body: Body::of(row, 0, (x, y), v).resting(), fuse_s, gun });
        }
    }

    /// The pixels the last resolve lifted, as bodies.
    pub fn lifted(&mut self, h: &Handoff, pixel_m: f32) {
        for l in &h.lifted {
            self.lifts += 1;
            self.bodies.push(Body::lifted(l, LIFT_ID + self.lifts, pixel_m));
        }
    }

    /// One step of `dt` seconds: every body under gravity then marched through the matter, a lifted pixel slow
    /// enough for the solver returned to it, then every grenade, whose fragments, if it bursts, fly from the next step.
    pub fn step<M: Matter>(&mut self, m: &mut M, h: &mut Handoff, draws: &mut Draws, guns: &[Gun], dt: f32) -> Vec<Flown> {
        let mut out = Vec::new();
        let g = m.gravity_m_s2();
        let vmax = m.v_solver();
        let mut keep = Vec::with_capacity(self.bodies.len());
        for mut b in std::mem::take(&mut self.bodies) {
            b.v[1] -= g * dt;
            b.age_s += dt;
            let (from, v0) = ([b.x, b.y], b.speed());
            let st = march(&mut b, m, h, draws, dt);
            let mut done = st.stopped || st.left;
            if st.left || b.age_s > ROUND_LIFE_S {
                add(&mut h.ledger.departed, b.momentum());
                done = true;
            } else if let Some(material) = b.matter
                && b.speed() <= vmax
            {
                rejoin(m, h, &b, material);
                done = true;
            }
            out.push(Flown::Round { id: b.id, mass_kg: b.mass_kg, from, v0, strike: st, done });
            if !done {
                keep.push(b);
            }
        }
        self.bodies = keep;
        let mut nades = Vec::with_capacity(self.nades.len());
        for mut n in std::mem::take(&mut self.nades) {
            n.fuse_s -= dt;
            n.body.v[1] -= g * dt;
            let st = march(&mut n.body, m, h, draws, dt);
            if st.left {
                add(&mut h.ledger.departed, n.body.momentum());
                continue;
            }
            // It bursts on the tick nearest its fuse, so a fuse of whole ticks is not a tick late to rounding.
            if n.fuse_s > 0.5 * dt {
                nades.push(n);
                continue;
            }
            let (x, y) = (n.body.x, n.body.y);
            if let Some(gun) = guns.get(n.gun)
                && let Some(row) = &gun.frag_round
            {
                // The grenade's own momentum stays with its pieces: the casing's share goes to the fragments
                // evenly, the charge's to the gas, which the ledger counts with the air.
                let share = row.mass_kg * gun.frags as f32 / n.body.mass_kg.max(1e-9);
                add(&mut h.ledger.to_air, [n.body.momentum()[0] * (1.0 - share), n.body.momentum()[1] * (1.0 - share)]);
                for f in 0..gun.frags {
                    let a = (f as f32 / gun.frags as f32) * std::f32::consts::TAU + draws.unit() * FRAG_JITTER_RAD;
                    let fs = gun.frag_speed_m_s();
                    let v = [a.cos() * fs + n.body.v[0], a.sin() * fs + n.body.v[1]];
                    let id = -(self.bursts * PER_BURST + i64::from(f) + 1);
                    self.bodies.push(Body::of(row, id, (x, y), v));
                }
            }
            out.push(Flown::Blast { at: [x, y] });
            self.bursts += 1;
        }
        self.nades = nades;
        out
    }
}

/// A lifted pixel slow enough for the solver rejoins it in the nearest open pixel at or above where it is, with the
/// momentum it has; refused, its momentum is unplaced.
fn rejoin(m: &mut impl Matter, h: &mut Handoff, b: &Body, material: u16) {
    let (px, py) = (b.x.floor() as i32, b.y.floor() as i32);
    let open = (0..RETURN_CLIMB_PX).map(|up| py + up).find(|&y| cell(m, px, y).kind == Kind::Empty);
    let placed = open.is_some_and(|y| m.place(b.x, y as f32 + (b.y - b.y.floor()), b.v, material));
    if placed {
        add(&mut h.ledger.applied, b.momentum());
    } else {
        h.refused += 1;
        add(&mut h.ledger.unplaced, b.momentum());
    }
}
