//! The game loop and its controllers on the page (pixel-game-4#273, #274, ADR 0111): jp-play's `Game` over this
//! world's hosts, the vehicles (tanks, turrets, machines) and the figures alike (`Seatable`). The page seats each host
//! as the player's or the CPU's, picks real time or turns, sends the player's intent through `player_input` and asks
//! `game_tick` each engine tick for every seat's; it applies them through each kind's drive and mount
//! (public/viewer/match.js). The CPU's preview is the engine's own (`strike::World`). Glue only.

use crate::GpuView;
use crate::character::Cast;
use crate::strike::World;
use jp_bodies::Bodies;
use jp_play::control::{FIGURE_HOST, HostView, Hosts, INTENT_FLOATS, Intent, Preview, host_view};
use jp_play::game::{Mode, Now};
use wasm_bindgen::prelude::*;

/// The world's hosts as the game reads them: a vehicle by its id, a figure by `FIGURE_HOST` plus its body's.
struct Seatable<'a> {
    bodies: &'a Bodies,
    cast: &'a Cast,
    s: f32,
}

impl Hosts for Seatable<'_> {
    fn view(&self, id: u32) -> Option<HostView> {
        if id >= FIGURE_HOST { self.cast.view(self.bodies, id - FIGURE_HOST, self.s) } else { host_view(self.bodies, id, self.s) }
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Plays in turns (`turns`) or real time from the start, the seats kept.
    pub fn game_mode(&mut self, turns: bool) {
        self.game.start(if turns { Mode::Turns } else { Mode::RealTime });
    }

    /// Seats host `id` (a vehicle's id, or `game_figure_host()` plus a figure's) on `team` (0 neutral: no turns, no
    /// one's target) as the CPU's (`cpu`) or the player's, its mass now its whole. False with no such host.
    pub fn game_seat(&mut self, id: u32, cpu: bool, team: u32) -> bool {
        let s = self.sim.settings.pixel_size_m;
        let seed = 0x5eed_0000 ^ (u64::from(id) << 8) ^ self.ticks;
        let hosts = Seatable { bodies: &self.sim.bodies, cast: &self.cast, s };
        self.game.seat(&hosts, id, cpu, team, seed)
    }

    /// What a figure's body id is added to for its host id in the game (jp-play `control::FIGURE_HOST`).
    pub fn game_figure_host(&self) -> u32 {
        FIGURE_HOST
    }

    /// No seats, real time: every host the page's again.
    pub fn game_clear(&mut self) {
        self.game.seats.clear();
        self.game.start(Mode::RealTime);
    }

    /// The CPU's error, m (data/match.toml `[cpu] spread_m`): for every CPU seated and those seated after.
    pub fn game_cpu_error(&mut self, spread_m: f32) {
        if !spread_m.is_finite() {
            return;
        }
        self.game.cpu.spread_m = spread_m.max(0.0);
        for q in &mut self.game.seats {
            q.ctl.set_spread(spread_m);
        }
    }

    /// The player's intent for host `id` (jp-play `Intent::floats`: throttle along the hull, lay, aim x, y, trigger,
    /// weapon slot, power, jump, steer) as the game lets it act now: held when it is not its turn.
    pub fn player_input(&mut self, id: u32, floats: Vec<f32>) -> Vec<f32> {
        self.game.player_input(id, Intent::from_floats(&floats)).floats().to_vec()
    }

    /// One engine tick of the game: the seats read from the bodies, the phase moved on, and every seat's intent, as
    /// host id then its `INTENT_FLOATS` numbers, for the page to apply. Empty with no seats.
    pub fn game_tick(&mut self) -> Vec<f32> {
        if self.game.seats.is_empty() {
            return Vec::new();
        }
        let s = self.sim.settings.pixel_size_m;
        let k = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let dt = self.tick_s;
        self.game.observe(&Seatable { bodies: &self.sim.bodies, cast: &self.cast, s }, &self.sim.bodies, k);
        let in_flight = !self.play.flight.rounds.is_empty() || !self.play.flight.nades.is_empty();
        let now = Now { in_flight, vmax_m_s: self.live.vmax, k, s, dt };
        let figures = self.game.figures();
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let mut oracle = Preview { m: &world, play: &self.play, dt, n: 0, figures: &figures };
        let out = self.game.tick(&mut oracle, &self.play, now);
        let mut f = Vec::with_capacity(out.len() * (INTENT_FLOATS + 1));
        for (id, i) in out {
            f.push(id as f32);
            f.extend(i.floats());
        }
        f
    }

    /// The game as JSON (jp-play `Game::json`): mode, phase, whose turn, the seats' health and the CPU's record, the
    /// turns played and where the shots came down.
    pub fn game_state(&self) -> String {
        self.game.json()
    }
}
