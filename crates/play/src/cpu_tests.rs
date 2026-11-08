use super::*;
use crate::game::{MATCH_TOML, rows};
use crate::preview::Arc;

/// A straight shot whose range goes with the charge, `RANGE_PX` at full: elevation and charge both matter, and one
/// plan lands where it is meant to.
const RANGE_PX: f32 = 400.0;
struct Line {
    n: u32,
}
impl Oracle for Line {
    fn arc(&mut self, _: u32, _: usize, from: [f32; 2], aim: f32, power: f32) -> Arc {
        self.n += 1;
        let r = RANGE_PX * power;
        let end = [from[0] + r * aim.cos(), from[1] + r * aim.sin()];
        Arc { points: vec![from, end], end, hit: true, t_s: 0.1 }
    }
    fn host_at(&self, at: [f32; 2]) -> Option<u32> {
        ((at[0] - 300.0).abs() < 10.0 && (at[1] - 20.0).abs() < 10.0).then_some(1)
    }
    fn flown(&self) -> u32 {
        self.n
    }
}

fn tank(id: u32, x: f32, facing: f32) -> HostView {
    let trunnion = [x, 25.0];
    let barrel_px = 10.0;
    let bore_rad = if facing > 0.0 { 0.0 } else { std::f32::consts::PI };
    HostView {
        id,
        kind: "tank".into(),
        centre: [x, 20.0],
        facing,
        muzzle: [trunnion[0] + barrel_px * bore_rad.cos(), 25.0],
        bore_rad,
        trunnion,
        barrel_px,
        elev_min: (-9.0f32).to_radians(),
        elev_max: 20.0f32.to_radians(),
        mass_kg: 1000.0,
        ..HostView::default()
    }
}

fn cpu(spread_m: f32) -> Cpu {
    let (_, row) = rows(MATCH_TOML).unwrap();
    Cpu::new(CpuRow { spread_m, ..row }, 7)
}

fn seen<'a>(me: &'a HostView, others: &'a [(HostView, u32)], fired: bool) -> Seen<'a> {
    Seen { me, others, team: 1, may_act: true, fired, new_turn: false, real_time: false, dt: 1.0 / 60.0, pixel_m: 0.1 }
}

#[test]
fn elevation_and_bore_undo_each_other() {
    for facing in [1.0, -1.0] {
        let mut me = tank(0, 0.0, facing);
        me.hull_rad = 0.1;
        for e in [-0.1f32, 0.0, 0.2, 0.34] {
            assert!((elevation_of(&me, me.bore_for(e)) - e).abs() < 1e-5, "{facing} {e}");
        }
    }
    assert!((wrap(3.0 * std::f32::consts::PI).abs() - std::f32::consts::PI).abs() < 1e-5 && wrap(0.5) == 0.5);
}

/// The search finds the elevation and charge that land on the target, through the oracle alone.
#[test]
fn the_search_lands_on_the_target() {
    let (_, row) = rows(MATCH_TOML).unwrap();
    for (facing, x) in [(1.0, 300.0), (-1.0, -250.0)] {
        let me = tank(0, 0.0, facing);
        let want = [x, 60.0];
        let mut s = Search::new(&row, &me, vec![(0, 0)], 0.0375);
        let mut o = Line { n: 0 };
        let mut ticks = 0;
        while !s.run(&me, None, want, row.evals_per_tick, &mut o) {
            ticks += 1;
        }
        let b = s.best.unwrap();
        assert!(b.miss_px < 1.0, "facing {facing}: {b:?}");
        assert!(ticks > 1 && o.n <= row.evals_per_tick * (ticks + 1), "spread over ticks, {} a tick at most", row.evals_per_tick);
        assert!(b.elev >= me.elev_min && b.elev <= me.elev_max);
    }
}

/// A CPU's turn: it thinks, searches, lays the gun (here the bore follows the aim at once), trims, holds the trigger
/// until the mount fires, and records the shot; it targets the other team, never its own or the neutral one.
#[test]
fn a_cpu_turn_ends_in_a_shot() {
    let play = Play::new(1).unwrap();
    let mut me = tank(0, 0.0, 1.0);
    let others = vec![(me.clone(), 1), (tank(5, 150.0, -1.0), 0), (tank(1, 300.0, -1.0), 2), (tank(4, 100.0, 1.0), 1)];
    let mut c = cpu(0.0);
    let mut o = Line { n: 0 };
    let mut fired = false;
    let mut trig = 0;
    for _ in 0..600 {
        let i = c.intent(&seen(&me, &others, fired), &mut o, &play);
        fired = false;
        if c.step == Step::Lay {
            assert!(i.aim.is_some());
            me.bore_rad = me.bore_for(c.lay_e);
            me.muzzle = me.muzzle_for(me.bore_rad);
        }
        if i.trigger {
            trig += 1;
            fired = trig == 3;
        }
        if c.step == Step::Done {
            break;
        }
    }
    assert_eq!(c.step, Step::Done);
    let shot = &c.shots[0];
    assert_eq!((shot.target, shot.centre), (1, [300.0, 20.0]), "the nearest enemy");
    // On the target, its line through the middle; the charge it lacks costs it under a pixel.
    assert!(shot.plan.on_target && shot.plan.score_px < 1.0, "{:?}", shot.plan);
    assert_eq!((shot.elev, shot.power), (shot.plan.elev, shot.plan.power), "no spread: the plan itself");
    assert!(c.report().unwrap().contains(r#""step":"done""#));
}

/// The error moves the plan's elevation and charge so that at the target's range the shot is off by about `spread_m`
/// each way; at 0 it lays the plan itself.
#[test]
fn the_spread_is_the_error() {
    let me = tank(0, 0.0, 1.0);
    let spread_m = 1.0;
    let mut c = cpu(spread_m);
    // A plan 30 m out: elevation and charge each off by about a thirtieth.
    let plan = Plan { slot: 0, row: 0, elev: 0.1, bore: 0.1, power: 0.5, end: [310.0, 25.0], hit: true, on_target: true, miss_px: 0.0, score_px: 0.0 };
    let n = 2000;
    let (mut se, mut sp) = (0.0, 0.0);
    for _ in 0..n {
        let (e, p) = c.spoil(&me, &plan, 0.1);
        se += (e - plan.elev).powi(2);
        sp += (p / plan.power - 1.0).powi(2);
    }
    let want = spread_m / 30.0;
    for sd in [(se / n as f32).sqrt(), (sp / n as f32).sqrt()] {
        assert!((sd - want).abs() < 0.1 * want, "sd {sd} against {want}");
    }
    c.set_spread(0.0);
    assert_eq!(c.spoil(&me, &plan, 0.1), (plan.elev, plan.power));
    c.set_spread(f32::NAN);
    assert_eq!(c.row.spread_m, 0.0);
    c.set_spread(-1.0);
    assert_eq!(c.row.spread_m, 0.0);
}

/// A host with nothing to fire (the Loader: no loadout row) drives toward its target, `moves_max` times, then is
/// through with its turn without firing, so the turn passes.
#[test]
fn an_unarmed_host_drives_at_its_target_then_passes() {
    let play = Play::new(1).unwrap();
    let mut me = HostView { kind: "loader".into(), ..tank(0, 0.0, -1.0) };
    let others = vec![(tank(1, 300.0, -1.0), 2)];
    let mut c = cpu(0.0);
    let mut o = Line { n: 0 };
    let mut drove = Vec::new();
    for _ in 0..2000 {
        let i = c.intent(&seen(&me, &others, false), &mut o, &play);
        assert!(!i.trigger && i.aim.is_none());
        if i.throttle != 0.0 {
            drove.push(i.throttle);
            me.centre[0] += i.throttle * me.facing;
        }
        if c.step == Step::Done {
            break;
        }
    }
    assert!(c.passed() && o.n == 0, "done without a shot or an arc flown");
    assert!(!drove.is_empty() && drove.iter().all(|&t| t == -1.0), "reverse along its -x facing, toward the target");
    assert!(me.centre[0] > 0.0, "nearer the target");
}

/// A figure's hand fires at full charge: its search is over the elevation alone, every arc flown at power 1.
#[test]
fn a_full_charge_host_is_searched_at_full_charge() {
    let (_, row) = rows(MATCH_TOML).unwrap();
    let me = HostView { full_charge: true, ..tank(0, 0.0, 1.0) };
    let mut s = Search::new(&row, &me, vec![(0, 0)], 0.0375);
    struct Full(Line);
    impl Oracle for Full {
        fn arc(&mut self, h: u32, r: usize, from: [f32; 2], aim: f32, power: f32) -> Arc {
            assert_eq!(power, 1.0);
            self.0.arc(h, r, from, aim, power)
        }
        fn host_at(&self, at: [f32; 2]) -> Option<u32> {
            self.0.host_at(at)
        }
        fn flown(&self) -> u32 {
            self.0.flown()
        }
    }
    let mut o = Full(Line { n: 0 });
    // Line's full-power reach is RANGE_PX from the muzzle, so put the target on that circle, inside the elevations.
    let a = 0.15_f32;
    let target = [me.muzzle[0] + RANGE_PX * a.cos(), me.muzzle[1] + RANGE_PX * a.sin()];
    while !s.run(&me, None, target, row.evals_per_tick, &mut o) {}
    let b = s.best.unwrap();
    assert!(b.power == 1.0 && b.miss_px < 2.0, "{b:?}");
    assert!(o.flown() < row.grid_elevations * row.grid_powers, "one charge, not a grid of them: {}", o.flown());
}
