//! The kinematic controller (ADR 0065 layer 1, ADR 0069): a box of whole pixels with a sub-pixel remainder, moved by
//! forces. On the ground the legs are a speed servo whose force the sole's friction caps; in the air only gravity and
//! pushes act. Contacts are impulses that take away the velocity into the surface; [`Controller::reset`] is the one
//! place a velocity is set outright.

use crate::Character;
use crate::data::ControllerParams;
use crate::ground::{PxBox, Support, Traction, fits, support};
use jp_base::dmath::sin_cos;
use jp_materials::Table;
use jp_play::Matter;

/// The most whole pixels moved along one axis in a tick (115 m/s at 3 cm, 58 at 1.5); the rest is dropped and
/// counted in [`Controller::capped`].
pub const MAX_PX_PER_TICK: i32 = 64;

/// A velocity away from the ground faster than this leaves it, m/s.
pub const LIFT_M_S: f32 = 0.05;

/// The slope scan reaches this many windows above and below the floor: a window of 9 columns sees up to 63 degrees.
pub const SLOPE_REACH_WINDOWS: i32 = 2;

/// What the player asks for this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// -1 to 1: the share of the speed wanted, to -x or +x.
    pub move_x: f32,
    pub run: bool,
    pub crouch: bool,
    /// Held; a press is the tick it goes from up to down.
    pub jump: bool,
    /// A world point to aim at, m, or none with the arms at rest. The figure turns to face it.
    pub aim: Option<[f32; 2]>,
    /// The trigger, held. The controller ignores it; the figure reports it with the hand and the aim.
    pub fire: bool,
}

/// What the world does to the figure this tick: a force held over it, N, and an impulse at its start, N s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub force_n: [f32; 2],
    pub impulse_n_s: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub(crate) params: ControllerParams,
    pub(crate) traction: Traction,
    pub(crate) body_kg: f32,
    pub(crate) carried_kg: f32,
    pub(crate) tick_s: f32,
    pub(crate) pixel_m: f32,
    /// Box sizes and the step, px.
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) crouch_h: i32,
    pub(crate) step_px: i32,
    pub(crate) window_px: i32,
    /// The box's lower left pixel and the remainder of the position past it, px.
    pub(crate) at: [i32; 2],
    pub(crate) sub: [f32; 2],
    pub(crate) v: [f32; 2],
    pub(crate) crouched: bool,
    pub(crate) grounded: bool,
    pub(crate) jumped: bool,
    pub(crate) held: bool,
    pub(crate) air_ticks: u32,
    pub(crate) since_press: Option<u32>,
    pub(crate) capped: u32,
    /// What the ground gave the box over the last step, N s: its normal push, the legs' drive, a landing's stop and a
    /// jump's push-off. The ground takes the opposite (docs/plans/figure2.md).
    pub(crate) contact_ns: [f32; 2],
    /// The hardest stop against matter on the last step, a landing or a wall, as the speed it took away, m/s.
    pub(crate) landed_m_s: f32,
}

impl Controller {
    /// The figure's controller on a grid of `pixel_m` stepped every `tick_s`. Errs when a sole row names no material
    /// or the grid is too coarse for the box.
    pub fn new(ch: &Character, table: &Table, pixel_m: f32, tick_s: f32) -> Result<Controller, String> {
        if !(pixel_m.is_finite() && pixel_m > 0.0 && tick_s.is_finite() && tick_s > 0.0) {
            return Err("controller: pixel_m and tick_s must be finite and above zero".into());
        }
        let p = ch.controller;
        let px = |m: f32| (m / pixel_m).round() as i32;
        let (w, h, crouch_h) = (px(p.width_m), px(p.height_m), px(p.crouch_height_m));
        if w < 1 || crouch_h < 1 || h > 4 * MAX_PX_PER_TICK {
            return Err(format!("controller: a {pixel_m} m pixel makes the box {w} x {h} px"));
        }
        let traction = Traction::new(table, &ch.sole)?;
        let body_kg = ch.skeleton.mass_kg();
        Ok(Controller {
            params: p,
            traction,
            body_kg,
            carried_kg: 0.0,
            tick_s,
            pixel_m,
            w,
            h,
            crouch_h,
            step_px: px(p.step_m),
            window_px: px(p.slope_window_m).max(1),
            at: [0, 0],
            sub: [0.0, 0.0],
            v: [0.0, 0.0],
            crouched: false,
            grounded: false,
            jumped: false,
            held: false,
            air_ticks: 0,
            since_press: None,
            capped: 0,
            contact_ns: [0.0, 0.0],
            landed_m_s: 0.0,
        })
    }

    /// Puts the figure's feet at `feet_m` (the box's bottom middle) moving at `v`; true when the box fits there.
    pub fn reset(&mut self, m: &impl Matter, feet_m: [f32; 2], v: [f32; 2]) -> bool {
        let fx = feet_m[0] / self.pixel_m - self.w as f32 / 2.0;
        let fy = feet_m[1] / self.pixel_m;
        self.at = [fx.round() as i32, fy.round() as i32];
        self.sub = [fx - self.at[0] as f32, fy - self.at[1] as f32];
        self.v = if v[0].is_finite() && v[1].is_finite() { v } else { [0.0, 0.0] };
        self.crouched = false;
        self.jumped = false;
        self.since_press = None;
        self.grounded = self.support(m).is_some();
        self.air_ticks = if self.grounded { 0 } else { u32::MAX / 2 };
        fits(m, self.bbox())
    }

    /// The feet: the box's bottom middle with the remainder, m.
    pub fn feet_m(&self) -> [f32; 2] {
        let x = self.at[0] as f32 + self.w as f32 / 2.0 + self.sub[0];
        [x * self.pixel_m, (self.at[1] as f32 + self.sub[1]) * self.pixel_m]
    }

    pub fn velocity(&self) -> [f32; 2] {
        self.v
    }

    pub fn bbox(&self) -> PxBox {
        PxBox { x: self.at[0], y: self.at[1], w: self.w, h: if self.crouched { self.crouch_h } else { self.h } }
    }

    /// Standing on something after the last step.
    pub fn grounded(&self) -> bool {
        self.grounded
    }

    pub fn crouched(&self) -> bool {
        self.crouched
    }

    pub fn step_px(&self) -> i32 {
        self.step_px
    }

    pub fn mass_kg(&self) -> f32 {
        self.body_kg + self.carried_kg
    }

    /// A load carried on the body, kg (a pack, a gun).
    pub fn carry(&mut self, kg: f32) {
        self.carried_kg = if kg.is_finite() { kg.max(0.0) } else { 0.0 };
    }

    pub fn traction(&self) -> &Traction {
        &self.traction
    }

    /// What the ground gave the box over the last step, N s; the ground takes the opposite.
    pub fn contact_ns(&self) -> [f32; 2] {
        self.contact_ns
    }

    /// The hardest stop against matter on the last step (a landing, a wall), the speed it took away, m/s.
    pub fn landed_m_s(&self) -> f32 {
        self.landed_m_s
    }

    /// Pixels of motion dropped at [`MAX_PX_PER_TICK`] since the start.
    pub fn capped(&self) -> u32 {
        self.capped
    }

    /// The ground under the box now: its slope, friction and the pixels it rests on; none in the air.
    pub fn ground(&self, m: &impl Matter) -> Option<Support> {
        self.support(m)
    }

    fn support(&self, m: &impl Matter) -> Option<Support> {
        support(m, self.bbox(), &self.traction, self.window_px, SLOPE_REACH_WINDOWS * self.window_px)
    }

    /// One tick.
    pub fn step(&mut self, m: &impl Matter, intent: Intent, push: Push) {
        let (dt, mass) = (self.tick_s, self.mass_kg());
        let finite = |a: [f32; 2]| if a[0].is_finite() && a[1].is_finite() { a } else { [0.0, 0.0] };
        let (j, force) = (finite(push.impulse_n_s), finite(push.force_n));
        self.v = [self.v[0] + j[0] / mass, self.v[1] + j[1] / mass];
        (self.contact_ns, self.landed_m_s) = ([0.0, 0.0], 0.0);

        let held = self.crouched && !fits(m, PxBox { h: self.h, ..self.bbox() });
        self.crouched = intent.crouch || held;

        let ground = self.support(m);
        let (s, c) = sin_cos(ground.map_or(0.0, |g| g.slope_rad));
        let (t, n) = ([c, s], [-s, c]);
        let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
        let on_ground = ground.is_some() && dot(self.v, n) <= LIFT_M_S;
        if on_ground {
            self.air_ticks = 0;
            self.jumped = false;
            let vn = dot(self.v, n);
            if vn < 0.0 {
                self.v = [self.v[0] - vn * n[0], self.v[1] - vn * n[1]];
                self.stopped([-vn * n[0], -vn * n[1]]);
            }
        } else {
            self.air_ticks = self.air_ticks.saturating_add(1);
        }

        let pressed = intent.jump && !self.held;
        self.held = intent.jump;
        self.since_press = if pressed { Some(0) } else { self.since_press.map(|k| k.saturating_add(1)) };
        let buffered = self.since_press.is_some_and(|k| k as f32 * dt <= self.params.buffer_s + 1e-6);
        let coyote = self.air_ticks as f32 * dt <= self.params.coyote_s + 1e-6;
        let mut jumping = false;
        if buffered && !self.jumped && (on_ground || coyote) {
            let push = self.params.leg_n * self.params.push_s;
            self.v[1] = self.v[1].max(0.0) + push / mass;
            if ground.is_some() {
                self.contact_ns[1] += push;
            }
            self.jumped = true;
            self.since_press = None;
            jumping = true;
        }

        let f = [force[0], force[1] - mass * m.gravity_m_s2()];
        let mut a = [f[0] / mass, f[1] / mass];
        if on_ground && !jumping {
            let normal = (-dot(f, n)).max(0.0);
            let speed = if self.crouched {
                self.params.crouch_m_s
            } else if intent.run {
                self.params.run_m_s
            } else {
                self.params.walk_m_s
            };
            let want = if intent.move_x.is_finite() { intent.move_x.clamp(-1.0, 1.0) * speed } else { 0.0 };
            let grip = (ground.map_or(0.0, |g| g.mu) * normal).min(self.params.drive_n);
            let drive = (mass * (want - dot(self.v, t)) / self.params.drive_tau_s.max(dt) - dot(f, t)).clamp(-grip, grip);
            let g = [normal * n[0] + drive * t[0], normal * n[1] + drive * t[1]];
            a = [a[0] + g[0] / mass, a[1] + g[1] / mass];
            self.contact_ns = [self.contact_ns[0] + g[0] * dt, self.contact_ns[1] + g[1] * dt];
        }
        let v_new = [self.v[0] + a[0] * dt, self.v[1] + a[1] * dt];
        let d = [(self.v[0] + v_new[0]) / 2.0 * dt / self.pixel_m, (self.v[1] + v_new[1]) / 2.0 * dt / self.pixel_m];
        self.v = v_new;

        if on_ground && !jumping && dot(self.v, n) <= LIFT_M_S {
            self.walk(m, d[0], t);
        } else {
            self.fly(m, d);
        }
        self.grounded = self.support(m).is_some() && dot(self.v, n) <= LIFT_M_S;
    }

    /// Matter stopped the box, changing its velocity by `dv`: the impulse it gave, and the hardest stop this step.
    fn stopped(&mut self, dv: [f32; 2]) {
        let mass = self.mass_kg();
        self.contact_ns = [self.contact_ns[0] + dv[0] * mass, self.contact_ns[1] + dv[1] * mass];
        self.landed_m_s = self.landed_m_s.max(dv[0].hypot(dv[1]));
    }

    /// Whole pixels of the remainder plus `d` on one axis, at most [`MAX_PX_PER_TICK`]; the remainder keeps the rest.
    fn take(&mut self, axis: usize, d: f32) -> i32 {
        let want = self.sub[axis] + d;
        let k = want.round();
        let n = (k as i32).clamp(-MAX_PX_PER_TICK, MAX_PX_PER_TICK);
        self.capped = self.capped.saturating_add((k as i32 - n).unsigned_abs());
        self.sub[axis] = if n as f32 == k { want - k } else { 0.0 };
        n
    }

    /// Along the ground: each pixel across steps up at most `step_px` to clear a rise and down at most `step_px` to
    /// keep the feet on a fall; past that it is a wall, or an edge walked off.
    fn walk(&mut self, m: &impl Matter, dx: f32, t: [f32; 2]) {
        self.sub[1] = 0.0;
        let n = self.take(0, dx);
        let dir = n.signum();
        for _ in 0..n.abs() {
            let b = self.bbox();
            let Some(up) = (0..=self.step_px).find(|&u| fits(m, b.moved(dir, u))) else {
                let vt = self.v[0] * t[0] + self.v[1] * t[1];
                self.v = [self.v[0] - vt * t[0], self.v[1] - vt * t[1]];
                self.stopped([-vt * t[0], -vt * t[1]]);
                self.sub[0] = 0.0;
                return;
            };
            let mut next = b.moved(dir, up);
            if up == 0
                && let Some(down) = (0..=self.step_px).find(|&k| !fits(m, next.moved(0, -k - 1)))
            {
                next = next.moved(0, -down);
            }
            self.at = [next.x, next.y];
        }
    }

    /// Through the air: across, then up or down, pixel by pixel; a pixel that does not fit stops that axis and the
    /// velocity along it.
    fn fly(&mut self, m: &impl Matter, d: [f32; 2]) {
        for (axis, &da) in d.iter().enumerate() {
            let n = self.take(axis, da);
            let dir = n.signum();
            for _ in 0..n.abs() {
                let next = if axis == 0 { self.bbox().moved(dir, 0) } else { self.bbox().moved(0, dir) };
                if !fits(m, next) {
                    let mut dv = [0.0, 0.0];
                    dv[axis] = -self.v[axis];
                    self.stopped(dv);
                    self.v[axis] = 0.0;
                    self.sub[axis] = 0.0;
                    break;
                }
                self.at = [next.x, next.y];
            }
        }
    }
}
