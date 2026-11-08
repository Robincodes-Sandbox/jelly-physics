//! Who drives a controllable (pixel-game-4#273, ADR 0111): every host in the world (a tank, a placed turret, a machine
//! such as the Loader, a figure) is told what to do by one controller, each tick, as an [`Intent`]: the player's keys,
//! pad and pointer ([`Player`], filled in by the page), or a machine ([`crate::cpu::Cpu`]). This is the one seam the
//! player and the CPU fill for every kind; each kind turns it into its own actuator's input, as the page does (the
//! tank's and turret's `drive`, a machine's jp-bodies `machine_drive::Intent`, a figure's jp-character
//! `controller::Intent`) and applies the trigger through its mount, so a CPU fires through the same mount, reload and
//! recoil as the player. What a controller sees of the world is a [`HostView`] per host, read through [`Hosts`] (the
//! vehicles from jp-bodies, `host_view`; the figures from the page's cast), and an [`Oracle`] that flies the next shot
//! ahead without touching anything (the engine's own preview, `preview.rs`).
//
// POTENTIAL: a machine's `steer`, a figure's `jump` and run as their own fields once a CPU wants them.

use crate::preview::Arc;
use crate::{Matter, Play};
use jp_bodies::{Bodies, Hit};

/// A figure's host id is its body's plus this: vehicles number theirs from 0 and figures are their puppet bodies, so
/// the two would meet; a world holds far fewer bodies than this.
pub const FIGURE_HOST: u32 = 1 << 20;

/// What a controllable is told to do for one tick. Fields a kind does not have are ignored by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intent {
    /// Drive along the host's own facing, -1 (full reverse) to 1: a tank's throttle, a character's walk.
    pub throttle: f32,
    /// The gun's elevation rate, -1 (down) to 1; laying by rate drops the aim point.
    pub lay: f32,
    /// The point the gun is laid on, world pixels; None, the rate above moves it.
    pub aim: Option<[f32; 2]>,
    /// The trigger held.
    pub trigger: bool,
    /// The weapon's slot in the host's loadout (data/mounts.toml).
    pub weapon: u32,
    /// The charge, a share of the muzzle speed, `mounts::POWER_MIN` to 1.
    pub power: f32,
    /// A character's jump (#271); a machine's steer (#272), -1 to 1.
    pub jump: bool,
    pub steer: f32,
}

impl Default for Intent {
    fn default() -> Intent {
        Intent { throttle: 0.0, lay: 0.0, aim: None, trigger: false, weapon: 0, power: 1.0, jump: false, steer: 0.0 }
    }
}

/// Numbers an intent takes as floats, for the page: throttle, lay, aim x, aim y (NaN for none), trigger, weapon,
/// power, jump, steer.
pub const INTENT_FLOATS: usize = 9;

impl Intent {
    pub fn floats(&self) -> [f32; INTENT_FLOATS] {
        let [ax, ay] = self.aim.unwrap_or([f32::NAN; 2]);
        let b = |x: bool| f32::from(u8::from(x));
        [self.throttle, self.lay, ax, ay, b(self.trigger), self.weapon as f32, self.power, b(self.jump), self.steer]
    }

    /// The intent in `f` (`floats`'s order); a short or non-finite row gives what it can, the rest the default. The
    /// ranges are held: throttle, lay and steer -1 to 1, power `POWER_MIN` to 1.
    pub fn from_floats(f: &[f32]) -> Intent {
        let at = |i: usize| f.get(i).copied().filter(|x| x.is_finite());
        let unit = |i: usize| at(i).map_or(0.0, |x| x.clamp(-1.0, 1.0));
        let aim = match (at(2), at(3)) {
            (Some(x), Some(y)) => Some([x, y]),
            _ => None,
        };
        Intent {
            throttle: unit(0),
            lay: unit(1),
            aim,
            trigger: at(4).is_some_and(|x| x > 0.5),
            weapon: at(5).map_or(0, |x| x.max(0.0) as u32),
            power: crate::mounts::clamp_power(at(6).unwrap_or(1.0)),
            jump: at(7).is_some_and(|x| x > 0.5),
            steer: unit(8),
        }
    }

    /// The intent of a host that may not act now (another's turn): it holds its gun where it was laid, its weapon and
    /// charge, and lets go of everything else.
    pub fn held(&self) -> Intent {
        Intent { throttle: 0.0, lay: 0.0, trigger: false, jump: false, steer: 0.0, ..*self }
    }
}

/// A host as a controller sees it, world pixels and radians.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostView {
    pub id: u32,
    pub kind: String,
    /// The hull's centre.
    pub centre: [f32; 2],
    /// +1 facing +x, -1 facing -x.
    pub facing: f32,
    /// The hull's angle from +x.
    pub hull_rad: f32,
    /// The muzzle, the bore's angle from +x, and the trunnion the bore turns about with the barrel's length from it.
    pub muzzle: [f32; 2],
    pub bore_rad: f32,
    pub trunnion: [f32; 2],
    pub barrel_px: f32,
    /// Elevation limits from the bore level along the facing.
    pub elev_min: f32,
    pub elev_max: f32,
    /// The parts' mass now, kg (damage strikes pixels out of them, jp-bodies damage.rs).
    pub mass_kg: f64,
    /// The hull's speed, m/s.
    pub speed_m_s: f32,
    /// Its shots fire at full charge whatever the intent's power (a figure's hand); a mount's take the charge.
    pub full_charge: bool,
    /// Its health, 0 to 1, where the host keeps one (a figure); None reads it from the mass lost.
    pub health: Option<f32>,
}

impl HostView {
    /// The bore's angle from +x for elevation `e` over the host's horizon along its facing.
    pub fn bore_for(&self, e: f32) -> f32 {
        if self.facing > 0.0 { self.hull_rad + e } else { self.hull_rad + std::f32::consts::PI - e }
    }

    /// Where the muzzle is with the bore at `bore_rad`.
    pub fn muzzle_for(&self, bore_rad: f32) -> [f32; 2] {
        [self.trunnion[0] + self.barrel_px * bore_rad.cos(), self.trunnion[1] + self.barrel_px * bore_rad.sin()]
    }
}

/// Vehicle `id` (a tank, a turret, a machine) as a controller sees it, with `s` the pixel's size, m; None with no
/// such vehicle. One without a gun (the Loader) has its muzzle and trunnion at the hull's centre along the hull.
pub fn host_view(bodies: &Bodies, id: u32, s: f32) -> Option<HostView> {
    let v = bodies.vehicles().iter().find(|v| v.id == id)?;
    let (b, p) = bodies.get(v.hull)?;
    let (cx, cy) = (b.mask.w as f32 * 0.5 * s, b.mask.h as f32 * 0.5 * s);
    let centre = [(p.x_m + cx * p.cos - cy * p.sin) / s, (p.y_m + cx * p.sin + cy * p.cos) / s];
    let (muzzle, d, barrel_px) = match bodies.muzzle(id) {
        Some((m, d, _)) => ([m[0] / s, m[1] / s], d, v.lay.barrel_m / s),
        None => (centre, [v.facing * p.cos, v.facing * p.sin], 0.0),
    };
    let parts = std::iter::once(v.hull).chain(v.stations.iter().copied()).chain(v.gun);
    let mass_kg = parts.filter_map(|id| bodies.get(id)).map(|(b, _)| b.mass.mass_kg).sum();
    Some(HostView {
        id,
        kind: v.kind.to_ascii_lowercase(),
        centre,
        facing: v.facing,
        hull_rad: p.sin.atan2(p.cos),
        muzzle,
        bore_rad: d[1].atan2(d[0]),
        trunnion: [muzzle[0] - barrel_px * d[0], muzzle[1] - barrel_px * d[1]],
        barrel_px,
        elev_min: v.lay.elev_min,
        elev_max: v.lay.elev_max,
        mass_kg,
        speed_m_s: p.vx_m_s.hypot(p.vy_m_s),
        full_charge: false,
        health: None,
    })
}

/// Where the game reads its hosts: each kind answers for its own ids.
pub trait Hosts {
    fn view(&self, id: u32) -> Option<HostView>;
}

/// The vehicles alone, `s` the pixel's size, m.
pub struct Vehicles<'a> {
    pub bodies: &'a Bodies,
    pub s: f32,
}

impl Hosts for Vehicles<'_> {
    fn view(&self, id: u32) -> Option<HostView> {
        if id >= FIGURE_HOST { None } else { host_view(self.bodies, id, self.s) }
    }
}

/// The host a body `hit` belongs to: its vehicle, or the figure it is (`figures`, their body ids).
pub fn host_of(hit: &Hit, figures: &[u32]) -> Option<u32> {
    hit.host.or_else(|| figures.contains(&hit.id).then_some(FIGURE_HOST + hit.id))
}

/// What a controller is handed each tick.
pub struct Seen<'a> {
    /// Its own host, and every other host with its team (0 for none, which no one targets).
    pub me: &'a HostView,
    pub others: &'a [(HostView, u32)],
    pub team: u32,
    /// It may act now (its turn, or real time), and whether its mount fired since the last tick.
    pub may_act: bool,
    pub fired: bool,
    /// A new turn of its own began this tick; and whether the game runs in real time (no turns).
    pub new_turn: bool,
    pub real_time: bool,
    pub dt: f32,
    /// The pixel's size, m.
    pub pixel_m: f32,
}

/// The next shot flown ahead: the arc of gun row `row` fired by `host` from `from` (world pixels) along `aim_rad` at
/// `power`, as the shot itself would fly, the world untouched.
pub trait Oracle {
    fn arc(&mut self, host: u32, row: usize, from: [f32; 2], aim_rad: f32, power: f32) -> Arc;
    /// The host whose body is at `at`, world pixels (where an arc ended), if any.
    fn host_at(&self, at: [f32; 2]) -> Option<u32>;
    /// Arcs flown so far, for the record.
    fn flown(&self) -> u32;
}

/// The engine's preview as the oracle: `Play::preview` against `m`, one tick of `dt` a point; `figures` the seated
/// figures' body ids, so a shot ending on one is on that host.
pub struct Preview<'a, M: Matter> {
    pub m: &'a M,
    pub play: &'a Play,
    pub dt: f32,
    pub n: u32,
    pub figures: &'a [u32],
}

impl<M: Matter> Oracle for Preview<'_, M> {
    fn arc(&mut self, host: u32, row: usize, from: [f32; 2], aim_rad: f32, power: f32) -> Arc {
        self.n += 1;
        self.play.preview(self.m, row, (from[0], from[1]), aim_rad, power, Some(host), self.dt)
    }
    fn host_at(&self, at: [f32; 2]) -> Option<u32> {
        self.m.body_hit(at[0], at[1]).and_then(|h| host_of(&h, self.figures))
    }
    fn flown(&self) -> u32 {
        self.n
    }
}

/// Makes a host's intent each tick.
pub trait Controller {
    fn intent(&mut self, seen: &Seen<'_>, oracle: &mut dyn Oracle, play: &Play) -> Intent;
    /// The controller's name for the page: "player", "cpu".
    fn name(&self) -> &'static str;
    /// The CPU's record, for the page and the checks; None for the player.
    fn report(&self) -> Option<String> {
        None
    }
    /// The CPU's error, m, where it has one.
    fn set_spread(&mut self, _spread_m: f32) {}
    /// The intent the page's input asks for, where the controller takes one (the player).
    fn want(&mut self, _want: Intent) {}
    /// It is through with its turn without firing (nothing to fire, or no shot it would take): the turn passes.
    fn passed(&self) -> bool {
        false
    }
}

/// The player: the intent the page last set from the keys, pad and pointer, held until changed.
#[derive(Clone, Debug, Default)]
pub struct Player {
    pub want: Intent,
}

impl Controller for Player {
    fn intent(&mut self, _: &Seen<'_>, _: &mut dyn Oracle, _: &Play) -> Intent {
        self.want
    }
    fn name(&self) -> &'static str {
        "player"
    }
    fn want(&mut self, want: Intent) {
        self.want = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An intent goes to floats and back unchanged, ranges held, a missing aim as NaN; a short or broken row gives the
    /// default for what it lacks.
    #[test]
    fn an_intent_survives_the_page() {
        let i = Intent { throttle: -0.5, lay: 1.0, aim: Some([12.5, 40.0]), trigger: true, weapon: 3, power: 0.42, jump: true, steer: 0.25 };
        assert_eq!(Intent::from_floats(&i.floats()), i);
        let none = Intent { aim: None, ..i };
        assert!(none.floats()[2].is_nan());
        assert_eq!(Intent::from_floats(&none.floats()), none);
        let wild = Intent::from_floats(&[9.0, -9.0, f32::NAN, 3.0, 1.0, -2.0, 0.0]);
        assert_eq!((wild.throttle, wild.lay, wild.aim, wild.weapon, wild.power), (1.0, -1.0, None, 0, crate::mounts::POWER_MIN));
        assert_eq!(Intent::from_floats(&[]), Intent::default());
        let h = i.held();
        assert_eq!((h.throttle, h.lay, h.trigger, h.aim, h.weapon, h.power), (0.0, 0.0, false, i.aim, 3, 0.42));
    }
}
