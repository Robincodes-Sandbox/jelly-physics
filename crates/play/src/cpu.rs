//! The first CPU player (pixel-game-4#273, ADR 0111): it picks the nearest enemy host, searches its weapons'
//! elevation and charge with the engine's own preview (`Oracle`, the arc the shot will fly) for a shot on the target,
//! spoils the plan by a draw of its error (`spread_m` at the target's range, the page's slider: what makes it
//! beatable), lays the gun and fires through the same mount as the player. With no plan on the target it drives toward
//! it and searches again. Its numbers are data/match.toml `[cpu]`.
//
// POTENTIAL: a smarter CPU reads the wind, leads a moving target, picks the weapon by the damage it would do, or is a
// Jev-scored opponent that judges "is this getting worse" from a run of its own shots.

use crate::control::{Controller, HostView, Intent, Oracle, Seen};
use crate::search::{Plan, Search};
use crate::{Draws, Play, guns, mounts};
use serde::Deserialize;

/// The CPU's numbers, data/match.toml `[cpu]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CpuRow {
    pub spread_m: f32,
    pub grid_elevations: u32,
    pub grid_powers: u32,
    pub refine_rounds: u32,
    pub evals_per_tick: u32,
    pub lay_tol_deg: f32,
    pub lay_max_s: f32,
    pub lay_hold_s: f32,
    pub lay_trim_per_s: f32,
    pub lay_trim_max_deg: f32,
    pub charge_worth_m: f32,
    pub think_s: f32,
    pub fire_wait_s: f32,
    pub move_s: f32,
    pub moves_max: u32,
    pub move_tilt_max_deg: f32,
    pub weapons: Vec<String>,
}

/// Where the CPU is in a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Not its turn.
    Idle,
    Think,
    Search,
    Move,
    Lay,
    Fire,
    /// Fired (or gave up) this turn.
    Done,
}

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Idle => "idle",
            Step::Think => "think",
            Step::Search => "search",
            Step::Move => "move",
            Step::Lay => "lay",
            Step::Fire => "fire",
            Step::Done => "done",
        }
    }
}

/// A shot the CPU fired: at whom (its centre then, world pixels), its plan, and the elevation (rad) and charge it was
/// laid at after its error.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub target: u32,
    pub centre: [f32; 2],
    pub plan: Plan,
    pub elev: f32,
    pub power: f32,
}

pub struct Cpu {
    pub row: CpuRow,
    draws: Draws,
    pub step: Step,
    clock_s: f32,
    moves: u32,
    /// The best score before its last move, px, and whether that move ended tipped too far.
    moved_from: Option<f32>,
    tipped: bool,
    target: Option<(u32, [f32; 2])>,
    /// The elevation it lays at, the plan's with its error.
    lay_e: f32,
    /// What it adds to `lay_e` to lay the gun there against its droop, rad, and how long it has lain within tolerance.
    trim: f32,
    held_s: f32,
    search: Option<Search>,
    searched: Vec<(u32, usize)>,
    pub plan: Option<Plan>,
    intent: Intent,
    throttle: f32,
    pub shots: Vec<Shot>,
}

impl Cpu {
    /// A CPU with `row`'s numbers drawing its error from its own stream under `seed`.
    pub fn new(row: CpuRow, seed: u64) -> Cpu {
        Cpu {
            row,
            draws: Draws::new(seed),
            step: Step::Think,
            clock_s: 0.0,
            moves: 0,
            moved_from: None,
            tipped: false,
            target: None,
            lay_e: 0.0,
            trim: 0.0,
            held_s: 0.0,
            search: None,
            searched: Vec::new(),
            plan: None,
            intent: Intent::default(),
            throttle: 0.0,
            shots: Vec::new(),
        }
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.clock_s = 0.0;
    }

    /// A standard normal draw (Box-Muller from two of its own draws).
    fn normal(&mut self) -> f32 {
        let u = self.draws.unit().max(f32::MIN_POSITIVE);
        let v = self.draws.unit();
        (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
    }

    /// The weapons it searches on `me`: (slot, gun row) for each name in `row.weapons` its loadout has as a gun row.
    fn weapons(&self, me: &HostView, play: &Play) -> Vec<(u32, usize)> {
        let Some(h) = play.hosts.iter().find(|h| h.kind.eq_ignore_ascii_case(&me.kind)) else { return Vec::new() };
        self.row
            .weapons
            .iter()
            .filter_map(|name| {
                let slot = h.weapon.iter().position(|w| &w.name == name)?;
                let w = &h.weapon[slot];
                if w.is_matter() || w.row == mounts::LASER {
                    return None;
                }
                Some((slot as u32, guns::index(&play.guns, &w.row)?))
            })
            .collect()
    }

    /// The nearest host of another team (not team 0, which no one targets).
    fn pick(seen: &Seen<'_>) -> Option<(u32, [f32; 2])> {
        let me = seen.me.centre;
        let d = |c: [f32; 2]| (c[0] - me[0]).hypot(c[1] - me[1]);
        seen.others
            .iter()
            .filter(|(h, team)| *team != 0 && *team != seen.team && h.id != seen.me.id)
            .min_by(|a, b| d(a.0.centre).total_cmp(&d(b.0.centre)))
            .map(|(h, _)| (h.id, h.centre))
    }

    fn think(&mut self, seen: &Seen<'_>, play: &Play) {
        let Some(t) = Self::pick(seen) else { return };
        self.target = Some(t);
        self.searched = self.weapons(seen.me, play);
        self.search = Some(Search::new(&self.row, seen.me, self.searched.clone(), seen.pixel_m));
        self.go(Step::Search);
    }

    /// Its error on `plan` from `me`: the elevation and the charge each moved by a normal draw of `spread_m` over the
    /// range to the plan's end, so at the target the shot is off by about `spread_m` each way.
    fn spoil(&mut self, me: &HostView, plan: &Plan, pixel_m: f32) -> (f32, f32) {
        let range_m = ((plan.end[0] - me.muzzle[0]).hypot(plan.end[1] - me.muzzle[1]) * pixel_m).max(pixel_m);
        let sd = self.row.spread_m.max(0.0) / range_m;
        let e = (plan.elev + self.normal() * sd).clamp(me.elev_min, me.elev_max);
        (e, mounts::clamp_power(plan.power * (1.0 + self.normal() * sd)))
    }

    /// The aim point for elevation `e`: along its bore from the trunnion, as far as the target.
    fn aim_point(&self, me: &HostView, e: f32) -> [f32; 2] {
        let c = self.target.map_or(me.muzzle, |t| t.1);
        let r = (c[0] - me.trunnion[0]).hypot(c[1] - me.trunnion[1]).max(me.barrel_px);
        let bore = me.bore_for(e);
        [me.trunnion[0] + r * bore.cos(), me.trunnion[1] + r * bore.sin()]
    }

    /// One tick of the shot's steps.
    fn advance(&mut self, seen: &Seen<'_>, oracle: &mut dyn Oracle) {
        let me = seen.me;
        match self.step {
            Step::Idle | Step::Done | Step::Think => {}
            Step::Search => {
                let (target, want) = self.target.map_or((None, me.centre), |t| (Some(t.0), t.1));
                let Some(s) = self.search.as_mut() else { return self.go(Step::Done) };
                if !s.run(me, target, want, self.row.evals_per_tick, oracle) {
                    return;
                }
                let best = s.best.clone();
                self.search = None;
                // A host with nothing to fire (the Loader) scores its distance to the target, and only drives.
                let unarmed = self.searched.is_empty() && self.target.is_some();
                let score_px = match &best {
                    Some(b) if !b.on_target => b.score_px,
                    None if unarmed => (want[0] - me.centre[0]).hypot(want[1] - me.centre[1]),
                    _ => f32::NAN,
                };
                if let Some(b) = &best {
                    self.plan = Some(b.clone());
                }
                if score_px.is_finite() && self.moves < self.row.moves_max {
                    // Toward the target first; back the other way once a move made it worse or tipped it up.
                    let worse = self.moved_from.is_some_and(|was| score_px > was);
                    self.throttle = match self.moved_from {
                        None => ((want[0] - me.centre[0]) * me.facing).signum(),
                        Some(_) if worse || self.tipped => -self.throttle,
                        Some(_) => self.throttle,
                    };
                    (self.moves, self.moved_from, self.tipped) = (self.moves + 1, Some(score_px.min(self.moved_from.unwrap_or(f32::MAX))), false);
                    return self.go(Step::Move);
                }
                let Some(best) = best else { return self.go(Step::Done) };
                let (e, power) = self.spoil(me, &best, seen.pixel_m);
                (self.lay_e, self.intent.weapon, self.intent.power) = (e, best.slot, power);
                self.intent.aim = Some(self.aim_point(me, e));
                (self.trim, self.held_s) = (0.0, 0.0);
                self.go(Step::Lay);
            }
            Step::Move => {
                let tilt = wrap(me.hull_rad).abs().min(wrap(me.hull_rad - std::f32::consts::PI).abs());
                self.tipped = tilt > self.row.move_tilt_max_deg.to_radians();
                if self.clock_s >= self.row.move_s || self.tipped {
                    self.throttle = 0.0;
                    self.search = Some(Search::new(&self.row, me, self.searched.clone(), seen.pixel_m));
                    self.go(Step::Search);
                }
            }
            Step::Lay => {
                // The gun lies a little under its joint's drive by its weight: the trim takes up what is left over,
                // slowly, so it never chases the swing of a gun still slewing; laid once it has held within tolerance.
                let off = wrap(self.lay_e - elevation_of(me, me.bore_rad));
                let max = self.row.lay_trim_max_deg.to_radians();
                self.trim = (self.trim + off * self.row.lay_trim_per_s * seen.dt).clamp(-max, max);
                self.intent.aim = Some(self.aim_point(me, self.lay_e + self.trim));
                self.held_s = if off.abs() <= self.row.lay_tol_deg.to_radians() { self.held_s + seen.dt } else { 0.0 };
                if self.held_s >= self.row.lay_hold_s || self.clock_s >= self.row.lay_max_s {
                    self.go(Step::Fire);
                }
            }
            Step::Fire => {
                if seen.fired || self.clock_s >= self.row.fire_wait_s {
                    if seen.fired
                        && let (Some((id, centre)), Some(plan)) = (self.target, self.plan.clone())
                    {
                        self.shots.push(Shot { target: id, centre, plan, elev: self.lay_e, power: self.intent.power });
                    }
                    self.go(Step::Done);
                }
            }
        }
    }
}

/// `a` within [-pi, pi).
pub fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    a - t * ((a + std::f32::consts::PI) / t).floor()
}

/// The elevation over `me`'s horizon along its facing of a bore at `bore_rad` (`HostView::bore_for` undone).
pub fn elevation_of(me: &HostView, bore_rad: f32) -> f32 {
    if me.facing > 0.0 { wrap(bore_rad - me.hull_rad) } else { wrap(me.hull_rad + std::f32::consts::PI - bore_rad) }
}

impl Controller for Cpu {
    fn intent(&mut self, seen: &Seen<'_>, oracle: &mut dyn Oracle, play: &Play) -> Intent {
        if !seen.may_act {
            if self.step != Step::Idle {
                self.go(Step::Idle);
            }
            return self.intent.held();
        }
        if seen.new_turn || self.step == Step::Idle {
            (self.moves, self.moved_from, self.tipped) = (0, None, false);
            self.go(Step::Think);
        }
        self.clock_s += seen.dt;
        if self.step == Step::Think && self.clock_s >= self.row.think_s {
            self.think(seen, play);
        }
        self.advance(seen, oracle);
        // In real time a fired shot is followed by the next once it has thought again.
        if self.step == Step::Done && seen.real_time && self.clock_s >= self.row.think_s {
            (self.moves, self.moved_from, self.tipped) = (0, None, false);
            self.go(Step::Think);
        }
        Intent {
            throttle: if self.step == Step::Move { self.throttle } else { 0.0 },
            lay: 0.0,
            trigger: self.step == Step::Fire,
            jump: false,
            steer: 0.0,
            ..self.intent
        }
    }
    fn name(&self) -> &'static str {
        "cpu"
    }
    /// Done in its own turn's aim: a shot fired would have moved the game on to settle.
    fn passed(&self) -> bool {
        self.step == Step::Done
    }
    fn report(&self) -> Option<String> {
        let plan = self.plan.as_ref().map_or("null".into(), Plan::json);
        let target = self.target.map_or(-1, |t| i64::from(t.0));
        Some(format!(
            r#"{{"step":"{}","target":{},"lay_deg":{:.3},"power":{:.4},"spread_m":{},"moves":{},"plan":{},"shots":{}}}"#,
            self.step.name(),
            target,
            self.lay_e.to_degrees(),
            self.intent.power,
            self.row.spread_m,
            self.moves,
            plan,
            self.shots.len()
        ))
    }
    fn set_spread(&mut self, spread_m: f32) {
        if spread_m.is_finite() {
            self.row.spread_m = spread_m.max(0.0);
        }
    }
}

#[cfg(test)]
#[path = "cpu_tests.rs"]
mod tests;
