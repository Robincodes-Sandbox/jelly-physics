//! The game loop over the controllers (pixel-game-4#274, ADR 0111): a seat per host, each with its controller and
//! team, and two ways to play. Real time, the default: every seat acts every tick. Turns: the seat whose turn it is
//! aims within `aim_s` and fires, the world runs until it settles (nothing in flight, the bodies and the matter calm
//! for `quiet_s`, `settle_max_s` at most), and the next seat in order has its turn. A seat's health is the share of
//! its parts' mass damage has not struck out (jp-bodies damage.rs), and a seat is out once it has lost
//! `knockout_share`; the match is over when one team is left. The engine runs in real time throughout: turns only
//! gate who may act. Numbers are data/match.toml.
//
// Every kind is seated the same way: the hosts are read through `control::Hosts` (vehicles, figures), so a seat is a
// tank, a turret, a machine or a figure alike.
// POTENTIAL: a figure's health from what strikes it (its puppet's mass is redrawn every tick, so mass loss reads
// nothing); teams of several, a wind change between turns, a shrinking aim time.

use crate::control::{Controller, FIGURE_HOST, HostView, Hosts, Intent, Oracle, Player, Seen, host_of};
use crate::cpu::{Cpu, CpuRow};
use crate::flight::Flight;
use crate::{Matter, Play, preview};
use jp_bodies::Bodies;
use serde::Deserialize;

pub const MATCH_TOML: &str = include_str!("../../../data/match.toml");

/// The turns' numbers, data/match.toml `[turns]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnsRow {
    pub aim_s: f32,
    pub settle_max_s: f32,
    pub quiet_s: f32,
    pub calm_body_m_s: f32,
    pub calm_matter_m_s: f32,
    pub knockout_share: f64,
    pub struck_within_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    turns: TurnsRow,
    cpu: CpuRow,
}

/// The rows in `text` (data/match.toml's shape).
pub fn rows(text: &str) -> Result<(TurnsRow, CpuRow), String> {
    let f: File = toml::from_str(text).map_err(|e| format!("match.toml: {e}"))?;
    let t = &f.turns;
    let ok = [t.aim_s, t.settle_max_s, t.quiet_s, t.calm_body_m_s, t.calm_matter_m_s].iter().all(|x| x.is_finite() && *x > 0.0);
    if !ok || !(t.knockout_share > 0.0 && t.knockout_share <= 1.0) {
        return Err("match.toml: a [turns] number out of range".into());
    }
    Ok((f.turns, f.cpu))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    RealTime,
    Turns,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The current seat aims: seconds left.
    Aim { left_s: f32 },
    /// The shot is out: seconds since, and seconds calm.
    Settle { t_s: f32, quiet_s: f32 },
    /// One team (or none) left.
    Over { winner: Option<u32> },
}

pub struct Seat {
    pub host: u32,
    pub team: u32,
    pub ctl: Box<dyn Controller>,
    /// The parts' mass when seated, kg; the share of it left over the knockout's, 0 to 1.
    pub mass0: f64,
    pub health: f32,
    pub out: bool,
    pub view: Option<HostView>,
    fired: bool,
    new_turn: bool,
    pub intent: Intent,
}

/// A turn played: its number, whose, the seconds aimed, whether it fired, and the seconds the world took to settle.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub n: u32,
    pub host: u32,
    pub aim_s: f32,
    pub fired: bool,
    pub settle_s: f32,
}

/// Where a host's shot came down, world pixels, the host it struck there if any, and the game's clock then, s.
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    pub host: u32,
    pub at: [f32; 2],
    pub struck: Option<u32>,
    pub t_s: f32,
}

/// A shot in flight followed to where it lands: the round's or the grenade's id, its last place and velocity.
struct Track {
    host: u32,
    id: i64,
    nade: bool,
    at: [f32; 2],
    v: [f32; 2],
}

pub struct Game {
    pub mode: Mode,
    pub turns: TurnsRow,
    pub cpu: CpuRow,
    pub seats: Vec<Seat>,
    pub current: usize,
    pub phase: Phase,
    pub turn_n: u32,
    pub log: Vec<Turn>,
    pub landings: Vec<Landing>,
    pub clock_s: f32,
    tracks: Vec<Track>,
    aimed_s: f32,
    calm: bool,
    /// What the settle last read: the fastest body awake and the fastest matter, m/s.
    pub body_m_s: f32,
    pub matter_m_s: f32,
}

impl Game {
    pub fn new() -> Result<Game, String> {
        let (turns, cpu) = rows(MATCH_TOML)?;
        Ok(Game {
            mode: Mode::RealTime,
            turns,
            cpu,
            seats: Vec::new(),
            current: 0,
            phase: Phase::Aim { left_s: 0.0 },
            turn_n: 0,
            log: Vec::new(),
            landings: Vec::new(),
            clock_s: 0.0,
            tracks: Vec::new(),
            aimed_s: 0.0,
            calm: false,
            body_m_s: 0.0,
            matter_m_s: 0.0,
        })
    }

    /// Seats host `id` of `hosts` (again, if seated) on `team` (0, neutral: no turns, no one's target), the CPU's or
    /// the player's, its mass now its whole; the CPU draws its error under `seed`.
    pub fn seat(&mut self, hosts: &dyn Hosts, id: u32, cpu: bool, team: u32, seed: u64) -> bool {
        let Some(view) = hosts.view(id) else { return false };
        let ctl: Box<dyn Controller> = if cpu { Box::new(Cpu::new(self.cpu.clone(), seed)) } else { Box::new(Player::default()) };
        let seat = Seat {
            host: id,
            team,
            ctl,
            mass0: view.mass_kg,
            health: 1.0,
            out: false,
            view: Some(view),
            fired: false,
            new_turn: false,
            intent: Intent::default(),
        };
        match self.seats.iter_mut().find(|q| q.host == id) {
            Some(q) => *q = seat,
            None => self.seats.push(seat),
        }
        true
    }

    /// Plays in `mode` from the start: the turns' log and the landings cleared, the first seat with a team to aim.
    pub fn start(&mut self, mode: Mode) {
        self.mode = mode;
        self.log.clear();
        self.landings.clear();
        self.tracks.clear();
        self.turn_n = 0;
        self.clock_s = 0.0;
        self.phase = Phase::Aim { left_s: 0.0 };
        self.current = self.seats.len();
        self.next_turn();
    }

    /// The seated figures' body ids (`control::host_of`).
    pub fn figures(&self) -> Vec<u32> {
        self.seats.iter().filter(|q| q.host >= FIGURE_HOST).map(|q| q.host - FIGURE_HOST).collect()
    }

    /// Whether `i` takes turns: on a team and still in.
    fn plays(&self, i: usize) -> bool {
        self.seats.get(i).is_some_and(|q| q.team != 0 && !q.out)
    }

    fn next_turn(&mut self) {
        if matches!(self.phase, Phase::Over { .. }) {
            return;
        }
        let n = self.seats.len();
        let from = if self.current >= n { n.saturating_sub(1) } else { self.current };
        self.current = (1..=n).map(|k| (from + k) % n.max(1)).find(|&i| self.plays(i)).unwrap_or(0);
        self.turn_n += 1;
        self.aimed_s = 0.0;
        self.phase = Phase::Aim { left_s: self.turns.aim_s };
        if let Some(q) = self.seats.get_mut(self.current) {
            q.new_turn = true;
        }
    }

    /// Whether seat `i` may act now.
    pub fn may_act(&self, i: usize) -> bool {
        let Some(q) = self.seats.get(i) else { return true };
        match (self.mode, self.phase) {
            (_, Phase::Over { .. }) => false,
            (Mode::RealTime, _) => !q.out,
            (Mode::Turns, Phase::Aim { .. }) => i == self.current && !q.out,
            (Mode::Turns, Phase::Settle { .. }) => false,
        }
    }

    /// The player's intent for host `id` from the page; returned as the game lets it act (held when it may not). A
    /// host with no seat is the page's alone and passes as it came.
    pub fn player_input(&mut self, id: u32, want: Intent) -> Intent {
        let Some(i) = self.seats.iter().position(|q| q.host == id) else { return want };
        let may = self.may_act(i);
        let q = &mut self.seats[i];
        if q.ctl.name() != "player" {
            return q.intent;
        }
        q.ctl.want(want);
        q.intent = if may { want } else { want.held() };
        q.intent
    }

    /// Host `id` fired: its shot is followed to where it lands (the newest round it owns, else the newest grenade in
    /// `flight`), and in turns the world now runs to settle.
    pub fn fired(&mut self, id: u32, flight: &Flight) {
        let Some(i) = self.seats.iter().position(|q| q.host == id) else { return };
        self.seats[i].fired = true;
        let round = flight.rounds.iter().filter(|r| r.host == Some(id)).max_by_key(|r| r.id).map(|r| (r.id, false, [r.x, r.y], r.v));
        let nade = || flight.nades.last().map(|n| (n.id as i64, true, [n.x, n.y], n.v));
        if let Some((rid, is_nade, at, v)) = round.or_else(nade) {
            self.tracks.retain(|t| t.host != id);
            self.tracks.push(Track { host: id, id: rid, nade: is_nade, at, v });
        }
        if self.mode == Mode::Turns && i == self.current && matches!(self.phase, Phase::Aim { .. }) {
            self.phase = Phase::Settle { t_s: 0.0, quiet_s: 0.0 };
        }
    }

    /// After the flight's step: each followed shot gone from `flight` came down where its last step met the world
    /// (`preview::landing`, as the preview's arc ends), and the rest move on.
    pub fn flown(&mut self, m: &impl Matter, flight: &Flight, dt: f32) {
        let t_s = self.clock_s;
        let figures = self.figures();
        let mut landed = Vec::new();
        self.tracks.retain_mut(|t| {
            let now = if t.nade {
                flight.nades.iter().find(|n| n.id as i64 == t.id && !n.stuck).map(|n| ([n.x, n.y], n.v))
            } else {
                flight.rounds.iter().find(|r| r.id == t.id).map(|r| ([r.x, r.y], r.v))
            };
            match now {
                Some((at, v)) => {
                    (t.at, t.v) = (at, v);
                    true
                }
                None => {
                    let at = preview::landing(m, t.at, t.v, None, true, Some(t.host), dt).map_or(t.at, |(p, _)| p);
                    landed.push(Landing {
                        host: t.host,
                        at,
                        struck: struck(m, t, at, self.turns.struck_within_m / m.pixel_m().max(f32::MIN_POSITIVE), &figures),
                        t_s,
                    });
                    false
                }
            }
        });
        self.landings.extend(landed);
    }

    /// Reads every seat's host from `hosts` (`k` the world's scale), health and knockouts with it, and whether
    /// `bodies` are calm.
    pub fn observe(&mut self, hosts: &dyn Hosts, bodies: &Bodies, k: f32) {
        let ko = self.turns.knockout_share;
        for q in &mut self.seats {
            q.view = hosts.view(q.host);
            q.health = q.view.as_ref().map_or(0.0, |v| v.health.unwrap_or_else(|| health(v.mass_kg / q.mass0.max(f64::MIN_POSITIVE), ko)));
            q.out = q.out || q.view.is_none() || q.health <= 0.0;
        }
        let calm = self.turns.calm_body_m_s * k.max(0.0).sqrt();
        self.body_m_s = bodies.iter().filter(|(_, p)| !p.sleeping).map(|(_, p)| p.vx_m_s.hypot(p.vy_m_s)).fold(0.0, f32::max);
        self.calm = self.body_m_s < calm;
    }

    /// One tick of `now.dt`: the phase moves on, then every seat's controller is asked for its intent, held where it
    /// may not act. Returns each seat's host and intent, for the page to apply.
    pub fn tick(&mut self, oracle: &mut dyn Oracle, play: &Play, now: Now) -> Vec<(u32, Intent)> {
        let Now { in_flight, vmax_m_s, k, s, dt } = now;
        self.clock_s += dt;
        self.phases(in_flight, vmax_m_s, k, dt);
        let others: Vec<(HostView, u32)> = self.seats.iter().filter(|q| !q.out).filter_map(|q| q.view.clone().map(|v| (v, q.team))).collect();
        let mut out = Vec::with_capacity(self.seats.len());
        for i in 0..self.seats.len() {
            let may = self.may_act(i);
            let q = &mut self.seats[i];
            let Some(me) = q.view.as_ref() else { continue };
            let seen = Seen {
                me,
                others: &others,
                team: q.team,
                may_act: may,
                fired: q.fired,
                new_turn: q.new_turn,
                real_time: self.mode == Mode::RealTime,
                dt,
                pixel_m: s,
            };
            let want = q.ctl.intent(&seen, oracle, play);
            q.intent = if may { want } else { want.held() };
            (q.fired, q.new_turn) = (false, false);
            out.push((q.host, q.intent));
        }
        out
    }

    fn phases(&mut self, in_flight: bool, vmax_m_s: f32, k: f32, dt: f32) {
        self.matter_m_s = vmax_m_s;
        let seated: Vec<u32> = self.seats.iter().filter(|q| q.team != 0).map(|q| q.team).collect();
        let mut left: Vec<u32> = self.seats.iter().filter(|q| q.team != 0 && !q.out).map(|q| q.team).collect();
        left.sort_unstable();
        left.dedup();
        if !matches!(self.phase, Phase::Over { .. }) && seated.iter().any(|t| *t != seated[0]) && left.len() <= 1 {
            self.phase = Phase::Over { winner: left.first().copied() };
            return;
        }
        if self.mode != Mode::Turns {
            return;
        }
        match self.phase {
            Phase::Aim { left_s } => {
                self.aimed_s += dt;
                let passed = self.seats.get(self.current).is_some_and(|q| q.ctl.passed());
                if !self.plays(self.current) || left_s - dt <= 0.0 || passed {
                    self.log_turn(false, 0.0);
                    self.next_turn();
                } else {
                    self.phase = Phase::Aim { left_s: left_s - dt };
                }
            }
            Phase::Settle { t_s, quiet_s } => {
                let calm = !in_flight && self.calm && vmax_m_s < self.turns.calm_matter_m_s * k.max(0.0).sqrt();
                let (t, q) = (t_s + dt, if calm { quiet_s + dt } else { 0.0 });
                if q >= self.turns.quiet_s || t >= self.turns.settle_max_s {
                    self.log_turn(true, t);
                    self.next_turn();
                } else {
                    self.phase = Phase::Settle { t_s: t, quiet_s: q };
                }
            }
            Phase::Over { .. } => {}
        }
    }

    fn log_turn(&mut self, fired: bool, settle_s: f32) {
        let host = self.seats.get(self.current).map_or(0, |q| q.host);
        self.log.push(Turn { n: self.turn_n, host, aim_s: self.aimed_s, fired, settle_s });
    }
}

/// The host a shot from `t` that stopped at `at` struck: a body of a host on its last step, from where it was to a
/// pixel past where it stopped, then within `within_px` of that (8 at most): the round strikes the pixels out of what it
/// hits, so a thin part such as a barrel may no longer be there.
fn struck(m: &impl Matter, t: &Track, at: [f32; 2], within_px: f32, figures: &[u32]) -> Option<u32> {
    let (dx, dy) = (at[0] - t.at[0], at[1] - t.at[1]);
    let len = dx.hypot(dy).max(f32::MIN_POSITIVE);
    let end = [at[0] + dx / len, at[1] + dy / len];
    let n = (len + 1.0).ceil() as usize;
    let host = |p: [f32; 2]| m.body_hit(p[0], p[1]).and_then(|h| host_of(&h, figures)).filter(|&h| h != t.host);
    let r = within_px.clamp(0.0, 8.0).ceil() as i32;
    (0..=n)
        .find_map(|k| {
            let f = k as f32 / n as f32;
            host([t.at[0] + (end[0] - t.at[0]) * f, t.at[1] + (end[1] - t.at[1]) * f])
        })
        .or_else(|| (-r..=r).flat_map(|i| (-r..=r).map(move |j| (i, j))).find_map(|(i, j)| host([at[0] + i as f32, at[1] + j as f32])))
}

/// The world at a tick, as the game reads it: anything flying, the matter's fastest (m/s), the world's scale, the
/// pixel's size (m) and the tick (s).
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub in_flight: bool,
    pub vmax_m_s: f32,
    pub k: f32,
    pub s: f32,
    pub dt: f32,
}

/// Health with `left` of the mass still there, 0 to 1: the share of `knockout` not yet lost.
pub fn health(left: f64, knockout: f64) -> f32 {
    ((left - (1.0 - knockout)) / knockout.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
#[path = "game_tests.rs"]
mod tests;
