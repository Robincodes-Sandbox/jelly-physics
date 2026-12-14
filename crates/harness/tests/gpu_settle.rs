//! Settle mode (ADR 0116, pixel-game-4#269): matter disturbed runs the full sim for `full_s`, then its regions are
//! damped to rest and fall asleep through ADR 0050's sleep; a disturbance restarts the clock of its own regions only.
//! The island's start disturbs everything at once (every age starts at zero); a splash in its sea at 6 s is the
//! blast, the sloshing water ADR 0050's sleep alone never brings to rest.

#![cfg(feature = "gpu")]

use jp_gpu::pore::UNITS_PER_PIXEL;
use jp_gpu::{Input, Live, SleepReading};
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::{self, SANDBOX_W, SceneId, WALL};
use jp_sim::Sim;
use std::collections::BTreeMap;

/// The island's live view with settle mode on or off, its sim, and the density; None without a GPU.
fn island(mode: bool) -> Option<(Live, Sim, i32)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
    sim.settings.settle_mode.enabled = mode;
    let d = scenes::sandbox_density(0.015);
    let (start, view) = flats::island(1, d, &sim.table, &sc);
    sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(400, 240, &sim.world, &sim.table, &sim.settings, 1000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, view));
    Some((live, sim, d))
}

/// `ticks` ticks, each one's sleep reading.
fn run(live: &mut Live, hz: u32, ticks: u32) -> Vec<SleepReading> {
    let dt = 1.0 / hz as f32;
    (0..ticks)
        .map(|_| {
            live.tick(dt, Input::default()).unwrap();
            live.matter.sleep_reading().unwrap()
        })
        .collect()
}

/// The mass: particles by material, water counted in pore units as particles x U plus the units grains hold (the pore
/// pass, ADR 0109, takes water particles into the sand), so the books hold whatever soaks in.
fn census(live: &Live, water: u16) -> BTreeMap<u16, u64> {
    let mut out = BTreeMap::new();
    for (_, m) in live.read_particles_of().unwrap() {
        *out.entry(m).or_insert(0) += if m == water { UNITS_PER_PIXEL as u64 } else { 1 };
    }
    let held: u64 = live.read_heat().unwrap().iter().map(|w| u64::from(w.1 & 0x00ff_ffff)).sum();
    *out.entry(water).or_insert(0) += held;
    out
}

/// The splash: the sea's left basin thrown up at 2 m/s, `SPLASH_S` into the run, both ways.
const SPLASH_S: u32 = 6;
fn splash(live: &mut Live, d: i32) {
    assert!(live.kick((WALL + 6) * d, 10 * d, (WALL + 44) * d, 38 * d, 0.0, 2.0), "the splash is taken");
}

// A still island may sleep naturally before the full window expires, with or without damping.
// Start both runs with the same small wave, below the 100 px/s disturbance threshold.
fn ripple(live: &mut Live, d: i32) {
    assert!(live.kick((WALL + 6) * d, 10 * d, (WALL + 44) * d, 38 * d, 0.0, 0.75));
}

#[test]
fn the_full_sim_then_settling_then_asleep_with_the_mass_exact() {
    let Some((mut live, sim, d)) = island(true) else { return };
    let hz = sim.settings.tick_hz;
    let water = sim.table.id("water").unwrap().0;
    let (full, _, _) = sim.settings.settle_mode.ticks(hz);
    live.wait().unwrap();
    let before = census(&live, water);
    ripple(&mut live, d);
    let mut on = run(&mut live, hz, SPLASH_S * hz);
    splash(&mut live, d);
    on.extend(run(&mut live, hz, 16 * hz));
    live.wait().unwrap();
    let after = census(&live, water);
    let (mut off_live, _, _) = island(false).unwrap();
    ripple(&mut off_live, d);
    let mut off = run(&mut off_live, hz, SPLASH_S * hz);
    splash(&mut off_live, d);
    off.extend(run(&mut off_live, hz, 16 * hz));
    for t in (0..on.len()).step_by(hz as usize / 2) {
        let (a, b) = (on[t].settle, off[t].settle);
        eprintln!(
            "{:>4.1} s  on: full {:>4} settling {:>4} asleep {:>4} quiet {:>4}   off: awake {:>4} asleep {:>4}",
            t as f32 / hz as f32,
            a.full,
            a.settling,
            a.asleep,
            a.quiet,
            b.full,
            b.asleep
        );
    }
    // The start disturbs everything at once: the full sim through the window, then settling, settled inside 6 s.
    let s0 = (SPLASH_S * hz) as usize;
    let first_settling = on.iter().position(|r| r.settle.settling > 0);
    let settled = on[..s0].iter().position(|r| r.settle.settled());
    let settled_off = off[..s0].iter().position(|r| r.settle.settled());
    eprintln!("first settling tick {first_settling:?} (full window {full}); settled at {settled:?} on, {settled_off:?} off");
    assert!(on[..full as usize - 1].iter().all(|r| r.settle.settling == 0), "nothing settles inside the full window");
    assert!(on[full as usize - 2].settle.full > 0, "the island is on the full sim through its window");
    assert!(first_settling.is_some_and(|t| t + 1 >= full as usize && t <= (full + 2) as usize), "settling starts as the window ends: {first_settling:?}");
    let at = settled.map(|t| on[t].settle);
    assert!(settled.is_some_and(|t| t < 6 * hz as usize), "with settle mode the island is settled inside 6 s: {settled:?}");
    assert!(at.is_some_and(|r| r.asleep >= 2 * r.quiet), "settled is two thirds asleep or more, the rest quiet: {at:?}");
    // The splash: the sea sloshes; without settle mode its jitter holds it awake, with it the sea is back to rest.
    let back = on[s0..].iter().position(|r| r.settle.settled());
    let all_asleep = on[s0..].iter().position(|r| r.settle.settled() && r.settle.quiet == 0);
    let back_off = off[s0..].iter().position(|r| r.settle.settled());
    eprintln!("after the splash: settled {back:?} on, {back_off:?} off; all asleep {all_asleep:?}");
    assert!(back.is_some_and(|t| t < 6 * hz as usize), "with settle mode the splashed sea is settled inside 6 s: {back:?}");
    assert!(all_asleep.is_some_and(|t| t < 14 * hz as usize), "and all of it asleep inside 14 s: {all_asleep:?}");
    let at8 = s0 + 8 * hz as usize - 1;
    let end = (on[at8].settle, off[at8].settle);
    assert!(end.0.asleep > end.1.asleep, "settle mode puts more to sleep 8 s after: {} on, {} off", end.0.asleep, end.1.asleep);
    let awake_on = end.0.full + end.0.settling;
    let awake_off = end.1.full + end.1.settling;
    assert!(awake_on * 4 <= awake_off.max(1), "settle mode brings the awake regions down 8 s after: {awake_on} on, {awake_off} off");
    assert!(back_off.is_none(), "without it the sea's jitter holds part of it awake through 16 s: {back_off:?}");
    assert_eq!(before, after, "settle mode takes no matter: particles by material, water in units with what the sand holds");
}

#[test]
fn a_disturbance_restarts_only_its_own_regions() {
    let Some((mut live, sim, d)) = island(true) else { return };
    let hz = sim.settings.tick_hz;
    let (full, _, _) = sim.settings.settle_mode.ticks(hz);
    let quiet = run(&mut live, hz, 6 * hz);
    let r0 = quiet[quiet.len() - 1].settle;
    let (mid, top) = ((WALL + SANDBOX_W / 2) * d, (WALL + 80) * d);
    assert!(live.kick(mid - 4 * d, top - 8 * d, mid + 4 * d, top + 2 * d, 0.0, 2.0), "the kick is taken");
    let after = run(&mut live, hz, 2);
    let r1 = after[1].settle;
    let held0 = r0.settling + r0.asleep;
    let held1 = r1.settling + r1.asleep;
    eprintln!("before the kick {r0:?}; two ticks on {r1:?}");
    assert!(r1.full > 0 && r1.awake_age.is_some_and(|a| a <= 2), "the kick's regions restart the full sim: {r1:?}");
    assert!(r1.full * 5 < r0.full + r0.settling + r0.asleep, "the kick restarts its neighbourhood, not the island: {r1:?}");
    assert!(held1 * 10 >= held0 * 8, "regions elsewhere keep settling or asleep: {held0} before, {held1} after");
    // And it comes back to rest through its own window.
    let rest = run(&mut live, hz, full + 4 * hz);
    let end = rest[rest.len() - 1].settle;
    let back = rest.iter().position(|r| r.settle.settled()).map(|t| (t + 2) as f32 / hz as f32);
    eprintln!("{} s on {end:?}; settled again {back:?} s after the kick", (full + 4 * hz) / hz);
    assert!(back.is_some_and(|s| s < 7.0), "it is settled again inside 7 s of the kick: {back:?}");
    assert!(end.full == 0, "past its window nothing is on the full sim: {end:?}");
    assert!(end.asleep * 10 >= r0.asleep * 9, "it falls asleep again: {} before, {} after", r0.asleep, end.asleep);
}

#[test]
#[ignore]
fn diagnose_awake() {
    let Some((mut live, sim, _)) = island(true) else { return };
    let hz = sim.settings.tick_hz;
    run(&mut live, hz, 8 * hz);
    let (w, across) = live.matter.sleep_regions().unwrap();
    let down = w.len() as u32 / 12 / across;
    for ry in (0..down).rev() {
        let row: String = (0..across)
            .map(|rx| {
                let o = ((ry * across + rx) * 12) as usize;
                let (flags, run, next, seen) = (w[o], w[o + 1], w[o + 5], w[o + 11]);
                let (pop, req) = (seen & 0x3fff_ffff, seen >> 30);
                if pop == 0 {
                    ' '
                } else if flags & 1 != 0 {
                    '.'
                } else if req & 2 != 0 {
                    'H'
                } else if req != 0 {
                    'R'
                } else if next & 2 != 0 {
                    if run > 20 { 's' } else { 'r' }
                } else {
                    'M'
                }
            })
            .collect();
        eprintln!("{ry:>3} |{row}|");
    }
}

