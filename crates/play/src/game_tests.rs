use super::*;
use crate::preview::Arc;

/// An oracle that flies nothing.
struct Nothing;
impl Oracle for Nothing {
    fn arc(&mut self, _: u32, _: usize, from: [f32; 2], _: f32, _: f32) -> Arc {
        Arc { points: vec![from], end: from, ..Arc::default() }
    }
    fn host_at(&self, _: [f32; 2]) -> Option<u32> {
        None
    }
    fn flown(&self) -> u32 {
        0
    }
}

fn view(id: u32, x: f32) -> HostView {
    HostView { id, kind: "tank".into(), centre: [x, 20.0], facing: 1.0, mass_kg: 1000.0, barrel_px: 10.0, elev_max: 0.3, ..HostView::default() }
}

/// Two players, teams 1 and 2, and a neutral seat, seated without bodies.
fn three() -> Game {
    let mut g = Game::new().unwrap();
    for (host, team) in [(0, 1), (1, 2), (2, 0)] {
        let v = view(host, 100.0 * host as f32);
        g.seats.push(Seat {
            host,
            team,
            ctl: Box::new(Player::default()),
            mass0: 1000.0,
            health: 1.0,
            out: false,
            view: Some(v),
            fired: false,
            new_turn: false,
            intent: Intent::default(),
        });
    }
    g
}

fn tick(g: &mut Game, in_flight: bool, vmax: f32) -> Vec<(u32, Intent)> {
    let play = Play::new(1).unwrap();
    g.tick(&mut Nothing, &play, Now { in_flight, vmax_m_s: vmax, k: 1.0, s: 0.1, dt: 1.0 / 60.0 })
}

#[test]
fn the_match_rows_load_and_are_checked() {
    let (t, c) = rows(MATCH_TOML).unwrap();
    assert!(t.aim_s > 0.0 && t.knockout_share > 0.0 && c.grid_elevations > 1 && !c.weapons.is_empty());
    assert!(rows(&MATCH_TOML.replace("aim_s = 20.0", "aim_s = -1.0")).is_err());
    assert!(rows(&MATCH_TOML.replace("aim_s", "aim_secs")).is_err(), "an unknown key");
}

/// Real time lets everyone act; in turns only the current seat does, the rest are held where they were laid.
#[test]
fn turns_gate_who_acts() {
    let mut g = three();
    let fire = Intent { trigger: true, throttle: 1.0, aim: Some([5.0, 5.0]), ..Intent::default() };
    assert_eq!(g.player_input(1, fire), fire, "real time: anyone acts");
    g.start(Mode::Turns);
    assert_eq!((g.current, g.turn_n), (0, 1));
    assert_eq!(g.player_input(0, fire), fire);
    let held = g.player_input(1, fire);
    assert!(!held.trigger && held.throttle == 0.0 && held.aim == Some([5.0, 5.0]), "not its turn: held");
    assert_eq!(g.player_input(9, fire), fire, "an unseated host is the page's");
    let out = tick(&mut g, false, 0.0);
    assert_eq!(out[0], (0, fire), "the tick gives the player what the page asked");
    assert_eq!(out[1].1, held, "and holds the one whose turn it is not");
}

/// A turn runs out unfired after `aim_s`; a fired turn settles once calm for `quiet_s`, and the turns go round the
/// seats with teams, the neutral one passed over.
#[test]
fn turns_time_out_settle_and_go_round() {
    let mut g = three();
    g.start(Mode::Turns);
    let aim_ticks = (g.turns.aim_s * 60.0).ceil() as usize + 1;
    for _ in 0..aim_ticks {
        tick(&mut g, false, 0.0);
    }
    assert_eq!((g.current, g.turn_n), (1, 2), "timed out to the next");
    assert!(!g.log[0].fired && (g.log[0].aim_s - g.turns.aim_s).abs() < 0.05);
    g.fired(1, &Flight::default());
    assert!(matches!(g.phase, Phase::Settle { .. }));
    for _ in 0..30 {
        tick(&mut g, true, 0.0);
    }
    assert!(matches!(g.phase, Phase::Settle { .. }), "in flight: not settled");
    g.calm = true;
    let quiet = (g.turns.quiet_s * 60.0).ceil() as usize + 1;
    for _ in 0..quiet {
        tick(&mut g, false, 0.0);
    }
    assert_eq!((g.current, g.turn_n), (0, 3), "settled, back to the first: the neutral seat has no turn");
    let t = &g.log[1];
    assert!(t.fired && t.host == 1 && t.settle_s > 0.5 && t.settle_s < 1.1, "{t:?}");
    // Matter moving keeps it from settling until the cap.
    g.fired(0, &Flight::default());
    let cap = (g.turns.settle_max_s * 60.0).ceil() as usize + 1;
    for _ in 0..cap {
        tick(&mut g, false, 50.0);
    }
    assert!((g.log[2].settle_s - g.turns.settle_max_s).abs() < 0.05, "{:?}", g.log[2]);
}

/// Health is the share of the knockout not lost; a team with no seat left loses, in either mode.
#[test]
fn a_knockout_ends_the_match() {
    assert_eq!(health(1.0, 0.04), 1.0);
    assert!((health(0.98, 0.04) - 0.5).abs() < 1e-5);
    assert_eq!(health(0.9, 0.04), 0.0);
    let mut g = three();
    g.start(Mode::Turns);
    tick(&mut g, false, 0.0);
    assert!(matches!(g.phase, Phase::Aim { .. }));
    g.seats[1].out = true;
    tick(&mut g, false, 0.0);
    assert_eq!(g.phase, Phase::Over { winner: Some(1) });
    assert!(!g.may_act(0), "over: no one acts");
    let out = tick(&mut g, false, 0.0);
    assert!(out.iter().all(|(_, i)| !i.trigger));
}

/// A CPU seat with nothing to fire (the Loader) drives its moves and passes its turn, well inside `aim_s`; a figure
/// is seated through the same hosts as a vehicle, by its own host id, and a body hit is its host's.
#[test]
fn an_unarmed_cpu_passes_and_a_figure_seats_like_a_vehicle() {
    let mut g = three();
    g.seats[0].view = Some(HostView { kind: "loader".into(), ..view(0, 0.0) });
    g.seats[0].ctl = Box::new(Cpu::new(g.cpu.clone(), 3));
    g.start(Mode::Turns);
    let mut n = 0;
    while g.turn_n == 1 && n < 2000 {
        tick(&mut g, false, 0.0);
        n += 1;
    }
    let t = &g.log[0];
    assert!(!t.fired && t.host == 0 && t.aim_s < 0.5 * g.turns.aim_s, "{t:?}");

    struct Two;
    impl Hosts for Two {
        fn view(&self, id: u32) -> Option<HostView> {
            (id == 4 || id == FIGURE_HOST + 4).then(|| HostView { kind: if id == 4 { "tank" } else { "figure" }.into(), ..view(id, 0.0) })
        }
    }
    assert!(g.seat(&Two, FIGURE_HOST + 4, true, 2, 1) && g.seat(&Two, 4, false, 1, 2) && !g.seat(&Two, 5, true, 1, 3));
    assert_eq!(g.figures(), vec![4]);
    let hit = |id, host| jp_bodies::Hit { id, host, material: 0, normal: [0.0; 2], kg_m3: 0.0 };
    assert_eq!(host_of(&hit(4, None), &g.figures()), Some(FIGURE_HOST + 4), "the figure's body");
    assert_eq!(host_of(&hit(4, Some(0)), &g.figures()), Some(0), "a vehicle's part");
    assert_eq!(host_of(&hit(7, None), &g.figures()), None, "loose debris");
}

/// A figure keeps its own health (its puppet's mass is redrawn each tick): the game reads it, not the mass, so a
/// match against a figure ends when its health runs out.
#[test]
fn a_figure_knocked_out_by_its_health_ends_the_match() {
    struct Hurt(f32);
    impl Hosts for Hurt {
        fn view(&self, id: u32) -> Option<HostView> {
            let figure = id == FIGURE_HOST + 4;
            Some(HostView { kind: if figure { "figure" } else { "tank" }.into(), health: figure.then_some(self.0), ..view(id, 0.0) })
        }
    }
    let mut g = Game::new().unwrap();
    assert!(g.seat(&Hurt(1.0), 0, true, 1, 1) && g.seat(&Hurt(1.0), FIGURE_HOST + 4, false, 2, 2));
    g.start(Mode::Turns);
    let bodies = jp_bodies::Bodies::default();
    g.observe(&Hurt(0.4), &bodies, 1.0);
    tick(&mut g, false, 0.0);
    assert!(!matches!(g.phase, Phase::Over { .. }), "hurt, not out");
    assert!((g.seats[1].health - 0.4).abs() < 1e-6, "the figure's own health, not its mass");
    g.observe(&Hurt(0.0), &bodies, 1.0);
    tick(&mut g, false, 0.0);
    assert_eq!(g.phase, Phase::Over { winner: Some(1) });
}
