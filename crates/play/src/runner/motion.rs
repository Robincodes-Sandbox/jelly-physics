//! Dry control uses authored distances. Water uses the world's buoyancy and gravity.
use super::{Cell, Runner};
use std::sync::OnceLock;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tuning {
    pub speed_px_s: f32,
    pub stride_m: f32,
    pub pour_stride: f32,
    pub ground_s: f32,
    pub bed_s: f32,
    pub steer_s: f32,
    pub coast_s: f32,
    pub gravity_px_s2: f32,
    pub launch_px_s: f32,
    pub cap_px_s: f32,
    pub safe_drop_px: f32,
    pub drop_hp_px: f32,
    pub step_px: i32,
    pub snap_px: i32,
    pub reach_px: i32,
    pub shoulder_px: i32,
    pub vault_px_s: f32,
    pub water_g: f32,
    pub grace_ticks: u8,
    pub buffer_ticks: u8,
    pub tap_height_px: f32,
    pub late_release: f32,
    pub wade_px: i32,
    pub wade_load: f32,
    pub wade_stride: f32,
    pub dive_g: f32,
    pub corner_px: i32,
    pub contact_grace_s: f32,
    pub spray_threshold_mps: f32,
    pub spray_hp_per_mps: f32,
    pub spray_max_hp: f32,
}

pub(super) fn tuning() -> &'static Tuning {
    static DATA: OnceLock<Tuning> = OnceLock::new();
    DATA.get_or_init(|| toml::from_str(include_str!("../../../../data/controls.toml")).unwrap_or_else(|e| panic!("controls.toml {e}")))
}

#[derive(Clone, Copy)]
struct Profile {
    grace: u8,
    buffer: u8,
    tap: f32,
    corner: i32,
    descent: f32,
    apex: u8,
    fall: f32,
    reach: i32,
}

#[derive(Default)]
pub(super) struct Jump {
    profile: Option<Profile>,
    hang: u8,
    grace: u8,
    queue: u8,
    active: bool,
    released: bool,
    room: i32,
    origin: f32,
}

impl Jump {
    pub(super) fn reset(&mut self) {
        *self = Self { profile: self.profile, ..Self::default() };
    }

    pub(super) fn gravity(&mut self, vy: f32, g: f32, dt: f32) -> f32 {
        let Some(p) = self.profile else { return g };
        if self.active && self.hang > 0 && vy.abs() <= g * dt {
            self.hang -= 1;
            return 0.25 * g;
        }
        if vy < 0. { g * p.descent } else { g }
    }

    pub(super) fn fall_limit(&self, scale: f32, limit: f32) -> f32 {
        self.profile.filter(|p| p.fall > 0.).map_or(limit, |p| (p.fall * scale).min(limit))
    }

    pub(super) fn begin(&mut self, supported: bool, vy: f32, press: bool) {
        let t = tuning();
        if supported && vy <= 0. {
            // A trailing foot may probe support again during a fall. Only a planted
            // foot or an actual landing earns a fresh window.
            if vy == 0. || self.grace == 0 {
                // finish() also runs on the last supported tick and on edge tick zero.
                self.grace = self.profile.map_or(t.grace_ticks + 2, |p| if p.grace == 0 { 0 } else { p.grace + 2 });
            }
            self.active = false;
        }
        if press {
            self.queue = self.profile.map_or(t.buffer_ticks, |p| p.buffer) + 1;
        }
    }

    // Cut only once. The remaining rise is measured from takeoff, so an
    // ordinary key press and a single-tick tap share the same low arc.
    pub(super) fn release(&mut self, y: f32, scale: f32, g: f32, dt: f32, vy: &mut f32) {
        if !self.active || self.released || *vy <= 0. {
            return;
        }
        self.released = true;
        let t = tuning();
        let tap = self.profile.map_or(t.tap_height_px, |p| p.tap);
        if tap == 0. {
            return;
        }
        let rise = y - self.origin;
        let remaining = (tap - rise).max(0.) * scale;
        let cap = (2. * g * remaining).sqrt() + 0.5 * g * dt;
        let continuation = ((rise - tap) / tap).clamp(0., 1.);
        *vy = vy.min(cap + continuation * t.late_release * *vy);
    }

    pub(super) fn launch(&mut self, supported: bool, d: i32, origin: f32) -> bool {
        if self.queue == 0 || (!supported && self.grace == 0) {
            return false;
        }
        *self = Self {
            profile: self.profile,
            hang: self.profile.map_or(0, |p| p.apex),
            active: true,
            origin,
            room: self.profile.map_or(tuning().corner_px, |p| p.corner) * d,
            ..Self::default()
        };
        true
    }

    pub(super) fn finish(&mut self) {
        self.grace = self.grace.saturating_sub(1);
        self.queue = self.queue.saturating_sub(1);
    }

    pub(super) fn bonk(&mut self) {
        self.active = false;
    }
}

impl Runner {
    /// Optional dry movement controls in design pixels and fixed ticks (ADR 0171).
    pub fn motion_profile(&mut self, values: &[f32]) -> bool {
        let &[grace, buffer, tap, corner, descent, apex, fall, reach] = values else { return false };
        if values.iter().any(|x| !x.is_finite() || *x < 0.)
            || [grace, buffer, corner, apex, reach].iter().any(|x| x.fract() != 0.)
            || grace > 15.
            || buffer > 15.
            || tap > 60.
            || corner > 6.
            || !(1.0..=2.0).contains(&descent)
            || apex > 4.
            || fall > 360.
            || reach > 4.
        {
            return false;
        }
        let p = Profile { grace: grace as u8, buffer: buffer as u8, tap, corner: corner as i32, descent, apex: apex as u8, fall, reach: reach as i32 };
        self.jump.profile = Some(p);
        self.jump.grace = self.jump.grace.min(p.grace);
        self.jump.queue = self.jump.queue.min(p.buffer);
        self.jump.room = self.jump.room.min(p.corner * self.d);
        self.jump.hang = self.jump.hang.min(p.apex);
        true
    }

    pub(super) fn catch_landing(&mut self, next: &mut [f32; 2], axis: f32, get: &impl Fn(i32, i32) -> Cell) -> bool {
        let Some(p) = self.jump.profile else { return false };
        if p.reach == 0 || axis == 0. || self.at[1].round() == next[1].round() {
            return false;
        }
        let y = next[1].round() as i32;
        for i in 1..=p.reach * self.d {
            let x = next[0] + axis.signum() * i as f32;
            if self.shape().hit([x, self.at[1]], get).is_some() {
                break;
            }
            if self.shape().soles.iter().any(|&[u, v]| {
                let c = get(x.round() as i32 + u, y + v);
                v <= self.d && c.hard && c.body == 0
            }) {
                self.at[0] = x;
                next[0] = x;
                return true;
            }
        }
        false
    }

    /// Catch a reachable shelf once near the top of a released jump. The normal
    /// sweep handles the climb, including moving edges and overhead obstructions.
    pub(super) fn vault(&mut self, scale: f32, get: &impl Fn(i32, i32) -> Cell) {
        let t = tuning();
        let axis = self.input.axis;
        if t.vault_px_s <= 0.
            || !self.jump.active
            || !self.jump.released
            || axis == 0.
            || self.v[1] < -t.vault_px_s * scale * 0.25
            || self.v[1] > t.vault_px_s * scale * 0.25
        {
            return;
        }
        let [x, y] = self.at.map(|v| v.round() as i32);
        let d = self.d;
        let hand = x + axis.signum() as i32 * t.reach_px * d;
        let high = y + t.shoulder_px * d;
        let low = y + t.step_px * d;
        if (low..high).step_by(d as usize).any(|h| get(hand, h).hard) && (high..=high + self.shape().h).step_by(d as usize).all(|h| !get(hand, h).hard) {
            self.v[1] = t.vault_px_s * scale;
            self.jump.active = false;
        }
    }

    pub(super) fn clear_lip(&mut self, next: [f32; 2], get: &impl Fn(i32, i32) -> Cell) -> bool {
        if !self.jump.active || self.jump.profile.is_some_and(|p| p.corner == 0) {
            return false;
        }
        // The raised wrist extends one pixel beyond the helmet. Tuck it by
        // switching to the narrower upright pose if the entire mask will fit.
        let tucked = if self.frame >= 6 { 8 } else { 2 };
        if self.jump.room == 0 && self.frames[tucked].hit(self.at, get).is_none() && self.frames[tucked].hit(next, get).is_none() {
            self.frame = tucked;
            self.at = next;
            return true;
        }
        let mut blocked = [false; 2];
        for step in 1..=self.jump.room {
            for (side, sign) in [-1., 1.].into_iter().enumerate() {
                let x = next[0] + sign * step as f32;
                blocked[side] |= self.shape().hit([x, self.at[1]], get).is_some();
                if !blocked[side] && self.shape().hit([x, next[1]], get).is_none() {
                    self.at = [x, next[1]];
                    self.jump.room -= step;
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(held: usize, again: bool, roof: bool) -> (f32, f32) {
        let mut r = Runner::new([0., 0.], 1);
        let mut high = 0_f32;
        let mut last = 0.;
        for t in 0..75 {
            r.input.jump = t == 4 || (again && t == 18);
            r.input.swim_held = (4..4 + held).contains(&t);
            r.step(1. / 60., 0.015, 9.81, [0.; 2], |_, y| Cell { hard: y < 0 || (roof && y >= 48), ..Cell::default() }, |_, _, _| {});
            high = high.max(r.at[1]);
            if r.at[1] > 2. {
                last = t as f32;
            }
        }
        assert!(r.grounded && r.at[1].abs() < 1.);
        (high, last)
    }

    #[test]
    fn ordinary_taps_stay_low() {
        let full = arc(40, false, false).0;
        for n in 1..=6 {
            let ratio = arc(n, false, false).0 / full;
            assert!((0.4..=0.5).contains(&ratio), "{n} ticks {ratio}");
        }
        assert!(arc(8, false, false).0 > full * 0.5);
    }

    #[test]
    fn dry_release_shortens_a_jump_and_a_second_press_cannot_restart_it() {
        let tap = arc(1, false, false);
        let held = arc(50, false, false);
        assert!(tap.0 > 18. && tap.0 + 8. < held.0 && tap.1 < held.1, "{tap:?} {held:?}");
        assert_eq!(held, arc(50, true, false));
        assert!(arc(50, false, true).0 < 21.);
    }

    #[test]
    fn dry_landing_cost_tracks_height_even_at_terminal_speed() {
        for d in [1, 2, 3] {
            let mut damage = 0.;
            for height in [5, 30, 59, 60, 61, 79, 80, 81, 120] {
                let mut r = Runner::new([30., (height * d) as f32], d);
                for _ in 0..90 {
                    r.step(1. / 60., 0.0375 / d as f32, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
                }
                assert!(r.grounded);
                let cost = 100. - r.health;
                assert!(cost >= damage && (height > 60 || cost == 0.) && (height < 80 || cost > 0.));
                damage = cost;
            }
        }
    }

    #[test]
    fn falling_from_spawn_has_no_grace_or_permanent_buffer() {
        let mut r = Runner::new([0., 130.], 1);
        r.input.jump = true;
        r.input.swim_held = true;
        for _ in 0..65 {
            r.step(1. / 60., 0.015, 9.81, [0.; 2], |_, y| Cell { hard: y < 0, ..Cell::default() }, |_, _, _| {});
            assert!(r.v[1] <= 0.);
        }
        assert!(r.grounded);
    }
}
