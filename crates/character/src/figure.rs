//! The figure (docs/plans/characters.md): the controller's box with the skeleton posed on it, and what a knock does.
//! Upright it stands, walks or is in the air, posed by the gait. A knock is an impulse into the box; past the capture
//! point (Hof, Gazendam and Sinke 2005: the COM at height l moving at v needs a step of v / sqrt(g / l) to stop) it
//! falls, the whole figure an inverted pendulum about its feet pulled over by m g l sin(theta), until it lies on the
//! ground. Down until the box is still, then a keyed get-up: lying, kneeling, standing.

use crate::Character;
use crate::controller::{Controller, Intent, Push};
use crate::gait::{Arms, Gait, Rig, to_world, turned};
use crate::skeleton::Pose2;
use jp_base::dmath::{DEG, atan2, exp, sin, sqrt};
use jp_materials::Table;
use jp_play::{Matter, cell};

/// What the figure is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Stand,
    Walk,
    Air,
    Fall,
    Down,
    GetUp,
}

impl State {
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(c: u8) -> Option<State> {
        [State::Stand, State::Walk, State::Air, State::Fall, State::Down, State::GetUp].get(usize::from(c)).copied()
    }

    pub fn upright(self) -> bool {
        matches!(self, State::Stand | State::Walk | State::Air)
    }
}

/// The get-up's middle key, kneeling: the hip and knee flexed, the trunk forward, the whole turned this far toward
/// the side it fell to.
const KNEEL_HIP_DEG: f32 = 100.0;
const KNEEL_KNEE_DEG: f32 = 120.0;
const KNEEL_LEAN_DEG: f32 = 30.0;
const KNEEL_TURN_DEG: f32 = 20.0;

/// The share of the get-up spent coming from lying to kneeling; the rest stands up.
const KNEEL_SHARE: f32 = 0.5;

/// The arms flung out ahead in a fall, shoulder and elbow.
const FALL_SHOULDER_DEG: f32 = 120.0;
const FALL_ELBOW_DEG: f32 = 20.0;

/// The move share under which the figure keeps the way it faces.
const TURN_SHARE: f32 = 0.05;

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn finite2(a: [f32; 2]) -> [f32; 2] {
    if a[0].is_finite() && a[1].is_finite() { a } else { [0.0, 0.0] }
}

#[derive(Clone, Debug)]
pub struct Figure {
    pub(crate) ch: Character,
    pub(crate) rig: Rig,
    pub(crate) ctl: Controller,
    pub(crate) pixel_m: f32,
    pub(crate) tick_s: f32,
    pub(crate) state: State,
    pub(crate) facing: f32,
    pub(crate) gait: Gait,
    pub(crate) aim_rad: f32,
    pub(crate) aiming: bool,
    pub(crate) fire: bool,
    /// The knock's velocity, m/s, decaying over the gait's time constant: a blast's rays over a few ticks add up.
    pub(crate) knock_m_s: [f32; 2],
    /// The fall's lean from upright, rad, positive toward +x, and its rate.
    pub(crate) theta: f32,
    pub(crate) omega: f32,
    /// The side it fell to, +1 or -1.
    pub(crate) side: f32,
    pub(crate) timer_s: f32,
    /// About the feet standing: the COM's height, m, and the moment of inertia, kg m^2.
    pub(crate) com_m: f32,
    pub(crate) inertia: f32,
    pub(crate) last_feet: [f32; 2],
    pub(crate) poses: Vec<Pose2>,
    pub(crate) falls: u32,
    /// What is left of it, 1 whole to 0 dead (harm.rs).
    pub(crate) health: f32,
    /// The change of speed the last tick's knock and landing gave it, m/s.
    pub(crate) hit_m_s: f32,
}

/// The figure's state in plain numbers, for the page and the CPU player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readout {
    pub feet_m: [f32; 2],
    pub v_m_s: [f32; 2],
    pub state: State,
    pub facing: f32,
    pub grounded: bool,
    pub hand_m: [f32; 2],
    pub aim_rad: f32,
    pub fire: bool,
    pub theta: f32,
    pub falls: u32,
    pub health: f32,
    pub hit_m_s: f32,
}

impl Figure {
    /// The figure `ch` (already at its scale) on a grid of `pixel_m` stepped every `tick_s`.
    pub fn new(ch: &Character, table: &Table, pixel_m: f32, tick_s: f32) -> Result<Figure, String> {
        let ctl = Controller::new(ch, table, pixel_m, tick_s)?;
        let rig = Rig::new(ch)?;
        // The swinging foot clears the highest step the box walks up and a pixel more: on a grid coarse beside the
        // figure (a toy on 3.75 cm sand) a lift under a pixel ploughs through the grains it walks over.
        let mut ch = ch.clone();
        ch.figure.lift_m = ch.figure.lift_m.max((ctl.step_px() + 1) as f32 * pixel_m);
        let sk = &ch.skeleton;
        let stand = sk.standing();
        let com = sk.com(&stand);
        let inertia: f32 = sk
            .segments
            .iter()
            .zip(&stand)
            .map(|(s, p)| {
                let [x, y] = p.along(s.com * s.length_m);
                s.mass_kg * (x * x + y * y + s.length_m * s.length_m / 12.0)
            })
            .sum();
        if !(com[1] > 0.0 && inertia > 0.0) {
            return Err("figure: the standing pose has no height or no inertia".into());
        }
        Ok(Figure {
            ch,
            rig,
            ctl,
            pixel_m,
            tick_s,
            state: State::Air,
            facing: 1.0,
            gait: Gait::default(),
            aim_rad: 0.0,
            aiming: false,
            fire: false,
            knock_m_s: [0.0, 0.0],
            theta: 0.0,
            omega: 0.0,
            side: 1.0,
            timer_s: 0.0,
            com_m: com[1],
            inertia,
            last_feet: [0.0, 0.0],
            poses: stand,
            falls: 0,
            health: 1.0,
            hit_m_s: 0.0,
        })
    }

    pub fn character(&self) -> &Character {
        &self.ch
    }

    pub fn controller(&self) -> &Controller {
        &self.ctl
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn facing(&self) -> f32 {
        self.facing
    }

    pub fn mass_kg(&self) -> f32 {
        self.ctl.mass_kg()
    }

    /// The segments in the world, m.
    pub fn poses(&self) -> &[Pose2] {
        &self.poses
    }

    /// The longest step the figure can stop a knock with, as a speed of the COM, m/s.
    pub fn capture_m_s(&self, g: f32) -> f32 {
        self.ch.figure.step_reach_m * sqrt(g.max(0.0) / self.com_m)
    }

    /// Stands the figure with its feet at `feet_m`, still and upright; true when its box fits there.
    pub fn place(&mut self, m: &impl Matter, feet_m: [f32; 2], facing: f32) -> bool {
        let ok = self.ctl.reset(m, feet_m, [0.0, 0.0]);
        self.state = if self.ctl.grounded() { State::Stand } else { State::Air };
        self.facing = if facing < 0.0 { -1.0 } else { 1.0 };
        self.gait = Gait::default();
        self.knock_m_s = [0.0, 0.0];
        (self.theta, self.omega, self.timer_s) = (0.0, 0.0, 0.0);
        self.last_feet = self.ctl.feet_m();
        self.pose(m, &Intent::default());
        ok
    }

    /// When the box no longer fits where it is (ground put on it, a body moved into it), lifts it to the nearest
    /// row it fits at within `most_px` above, keeping its motion; false when it fits nowhere there.
    pub fn unstick(&mut self, m: &impl Matter, most_px: i32) -> bool {
        let b = self.ctl.bbox();
        let Some(up) = (0..=most_px.max(0)).find(|&u| crate::ground::fits(m, b.moved(0, u))) else { return false };
        if up > 0 {
            let feet = self.ctl.feet_m();
            self.ctl.reset(m, [feet[0], feet[1] + up as f32 * self.pixel_m], self.ctl.velocity());
        }
        true
    }

    /// One tick: `intent` from the player, `push` from the world (a knock's impulse, N s, capped at
    /// `knock_max_m_s` of the figure's speed; the rest is not taken).
    pub fn step(&mut self, m: &impl Matter, intent: Intent, push: Push) {
        let (dt, g, mass) = (self.tick_s, m.gravity_m_s2(), self.ctl.mass_kg());
        let f = self.ch.figure.clone();
        let mut j = finite2(push.impulse_n_s);
        let dv = sqrt(j[0] * j[0] + j[1] * j[1]) / mass;
        if dv > f.knock_max_m_s {
            let k = f.knock_max_m_s / dv;
            j = [j[0] * k, j[1] * k];
        }
        let decay = exp(-dt / f.gait_tau_s);
        self.knock_m_s = [self.knock_m_s[0] * decay + j[0] / mass, self.knock_m_s[1] * decay + j[1] / mass];
        let push = Push { force_n: finite2(push.force_n), impulse_n_s: j };
        if self.state.upright() && self.knock_m_s[0].abs() > self.capture_m_s(g) {
            self.topple(self.knock_m_s[0]);
        }
        let alive = self.health > 0.0;
        let held = if self.state.upright() && alive { intent } else { Intent { crouch: true, ..Intent::default() } };
        self.ctl.step(m, held, push);
        let hurt = self.take_harm(dv.min(f.knock_max_m_s), self.ctl.landed_m_s());
        if hurt && self.state.upright() {
            self.topple(self.knock_m_s[0]);
        }

        let v = self.ctl.velocity();
        let speed = sqrt(v[0] * v[0] + v[1] * v[1]);
        match self.state {
            State::Stand | State::Walk | State::Air => {
                self.state = if !self.ctl.grounded() {
                    State::Air
                } else if speed > f.still_m_s || intent.move_x.abs() > TURN_SHARE {
                    State::Walk
                } else {
                    State::Stand
                };
            }
            State::Fall => {
                if self.ctl.grounded() {
                    self.omega += mass * g * self.com_m * sin(self.theta) / self.inertia * dt;
                }
                let next = self.theta + self.omega * dt;
                let lying = core::f32::consts::FRAC_PI_2;
                let walled = self.walled(m, next);
                self.theta = if walled { self.clear_lean(m, self.theta, next) } else { next };
                let walled = walled && !self.rebound(m);
                if walled || self.theta.abs() >= lying || !self.theta.is_finite() {
                    self.theta = if self.theta.is_finite() { self.theta.clamp(-lying, lying) } else { self.side * lying };
                    self.omega = 0.0;
                    self.state = State::Down;
                    self.timer_s = 0.0;
                }
            }
            State::Down => {
                if self.walled(m, self.theta) && !self.walled(m, 0.0) {
                    self.theta = self.clear_lean(m, 0.0, self.theta);
                }
                let still = speed < f.down_still_m_s && self.ctl.grounded() && self.health > 0.0;
                self.timer_s = if still { self.timer_s + dt } else { 0.0 };
                if self.timer_s >= f.down_still_s {
                    self.state = State::GetUp;
                    self.timer_s = 0.0;
                }
            }
            State::GetUp => {
                self.timer_s += dt;
                if self.timer_s >= f.getup_s {
                    (self.state, self.theta, self.timer_s) = (State::Stand, 0.0, 0.0);
                    self.gait = Gait::default();
                }
            }
        }
        self.pose(m, &intent);
    }

    /// The ground's height under world x, m, from the column scanned `reach` pixels about `y_m`; none when the
    /// column is solid or empty throughout.
    fn surface(&self, m: &impl Matter, x_m: f32, y_m: f32, reach: i32) -> Option<f32> {
        let (x, y) = ((x_m / self.pixel_m).floor() as i32, (y_m / self.pixel_m).round() as i32);
        if cell(m, x, y + reach).kind.solid() {
            return None;
        }
        (y - reach..y + reach).rev().find(|&k| cell(m, x, k).kind.solid()).map(|k| (k + 1) as f32 * self.pixel_m)
    }

    /// The ground's height at world x relative to `feet`, between columns linearly, m.
    fn ground_at(&self, m: &impl Matter, feet: [f32; 2], x_m: f32, reach: i32) -> f32 {
        let p = self.pixel_m;
        let u = x_m / p - 0.5;
        let x0 = u.floor();
        let t = u - x0;
        let h = |x: f32| self.surface(m, (x + 0.5) * p, feet[1], reach).unwrap_or(feet[1]) - feet[1];
        let max = self.rig.leg_m();
        (h(x0) * (1.0 - t) + h(x0 + 1.0) * t).clamp(-max, max)
    }

    pub(crate) fn pose(&mut self, m: &impl Matter, intent: &Intent) {
        let ch = &self.ch;
        let f = &ch.figure;
        let dt = self.tick_s;
        let feet = self.ctl.feet_m();
        let v = self.ctl.velocity();
        let walk = ch.controller.walk_m_s;
        if self.state.upright() {
            if let Some(a) = intent.aim.filter(|a| a[0].is_finite() && a[1].is_finite()) {
                if (a[0] - feet[0]).abs() > self.pixel_m {
                    self.facing = (a[0] - feet[0]).signum();
                }
                let shoulder = feet[1] + 0.8 * ch.skeleton.height_m;
                let want = atan2(a[1] - shoulder, (a[0] - feet[0]).abs());
                let most = f.aim_slew_rad_s * dt;
                self.aim_rad = if self.aiming { self.aim_rad + (want - self.aim_rad).clamp(-most, most) } else { want };
                self.aiming = true;
            } else {
                self.aiming = false;
                if intent.move_x.abs() > TURN_SHARE {
                    self.facing = intent.move_x.signum();
                }
            }
            self.fire = intent.fire;
        } else {
            self.aiming = false;
            self.fire = false;
        }
        let dx = (feet[0] - self.last_feet[0]) * self.facing;
        self.last_feet = feet;
        let grounded = self.ctl.grounded();
        if self.state.upright() && grounded {
            self.gait.advance(dx, v[0], walk, f.stride_m, f.gait_tau_s, dt);
        } else {
            self.gait.advance(0.0, 0.0, walk, f.stride_m, f.gait_tau_s, dt);
        }
        let reach = 2 * self.ctl.step_px().max(1) + 2;
        let facing = self.facing;
        let poses = if self.state.upright() {
            let lean = f.trunk_lean_deg * DEG * (v[0] * facing / walk.max(1e-3)).clamp(-1.0, 1.5);
            let arms = if self.aiming { Arms::Aim(self.aim_rad) } else { Arms::Swing };
            let ground = |x: f32| self.ground_at(m, feet, feet[0] + facing * x, reach);
            let crouch = self.ctl.crouched();
            let (root, q) = self.rig.upright(ch, self.gait, ground, arms, crouch, !grounded, lean);
            to_world(&ch.skeleton.pose(root, &q), feet, facing)
        } else {
            let (turn, q) = self.fallen();
            self.lying_pose(feet, turn, &q)
        };
        if poses.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.a.is_finite()) {
            self.poses = poses;
        }
    }

    /// The pose off its feet turned `turn` about them (toward +x positive) with joint angles `q`, lifted so its
    /// lowest point is at the feet's height.
    pub(crate) fn lying_pose(&self, feet: [f32; 2], turn: f32, q: &[f32]) -> Vec<Pose2> {
        let sk = &self.ch.skeleton;
        let local = sk.pose([0.0, 0.0], q);
        let low = sk.lowest(&local);
        let local: Vec<Pose2> = local.into_iter().map(|p| Pose2 { y: p.y - low, ..p }).collect();
        let world = turned(&to_world(&local, feet, self.facing), feet, -turn);
        let low = sk.lowest(&world);
        world.into_iter().map(|p| Pose2 { y: p.y + feet[1] - low, ..p }).collect()
    }

    /// Off its feet: the turn about the feet (toward +x positive) and the joint angles.
    pub(crate) fn fallen(&self) -> (f32, Vec<f32>) {
        let sk = &self.ch.skeleton;
        let p = &self.rig.parts;
        let n = sk.segments.len();
        let mut lie = self.lying_q(self.theta);
        match self.state {
            State::GetUp => {
                let mut kneel = vec![0.0f32; n];
                for i in 0..2 {
                    kneel[p.thigh[i]] = KNEEL_HIP_DEG * DEG;
                    kneel[p.shank[i]] = KNEEL_KNEE_DEG * DEG;
                }
                kneel[p.abdomen] = KNEEL_LEAN_DEG * DEG;
                let stand = vec![0.0f32; n];
                let u = self.timer_s / self.ch.figure.getup_s.max(self.tick_s);
                let lying = self.theta;
                let kneel_turn = self.side * (KNEEL_TURN_DEG * DEG).min(self.theta.abs());
                let (a, b, ta, tb, w) = if u < KNEEL_SHARE {
                    (&lie, &kneel, lying, kneel_turn, smooth(u / KNEEL_SHARE))
                } else {
                    (&kneel, &stand, kneel_turn, 0.0, smooth((u - KNEEL_SHARE) / (1.0 - KNEEL_SHARE)))
                };
                let mut q: Vec<f32> = a.iter().zip(b).map(|(x, y)| x + (y - x) * w).collect();
                sk.clamp(&mut q);
                (ta + (tb - ta) * w, q)
            }
            _ => {
                sk.clamp(&mut lie);
                (self.theta, lie)
            }
        }
    }

    /// The joint angles lying leant `theta`: the arms fling out as the fall goes, all the way lying flat.
    pub(crate) fn lying_q(&self, theta: f32) -> Vec<f32> {
        let p = &self.rig.parts;
        let share = if theta.is_finite() { (theta.abs() / core::f32::consts::FRAC_PI_2).min(1.0) } else { 1.0 };
        let mut q = vec![0.0f32; self.ch.skeleton.segments.len()];
        for i in 0..2 {
            q[p.upper_arm[i]] = share * FALL_SHOULDER_DEG * DEG;
            q[p.forearm[i]] = share * FALL_ELBOW_DEG * DEG;
        }
        q
    }

    pub fn readout(&self) -> Readout {
        let p = &self.rig.parts;
        let sk = &self.ch.skeleton;
        let hand = p.hand[0];
        let hand_m = self.poses.get(hand).map_or(self.ctl.feet_m(), |h| h.along(sk.segments[hand].length_m));
        Readout {
            feet_m: self.ctl.feet_m(),
            v_m_s: self.ctl.velocity(),
            state: self.state,
            facing: self.facing,
            grounded: self.ctl.grounded(),
            hand_m,
            aim_rad: if self.aiming { self.aim_rad } else { 0.0 },
            fire: self.fire,
            theta: self.theta,
            falls: self.falls,
            health: self.health,
            hit_m_s: self.hit_m_s,
        }
    }
}
