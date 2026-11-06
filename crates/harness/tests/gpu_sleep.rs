//! ADR 0050 stage B: what an edit wakes. An island left alone falls largely asleep; a small bite erased from its summit
//! wakes the regions round the bite and leaves the rest asleep. The wake rectangles once read their margin from a
//! word that also carried the tick rate, so every rectangle grew by about 15000 px and any edit woke the whole world.
//!
//! The island is still falling asleep at 6 s, so the bite is judged against a control run from the same state with no
//! bite, not against the count before it. At 3f99b66 (ADR 0102, compacted soil): 193 regions asleep at 6 s, 200 two
//! ticks later with no bite, 197 with it. Without the compaction deadband: 192, 190 and 187.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::{self, SANDBOX_W, SceneId, WALL};

/// Regions asleep after 6 s of the island alone, then two ticks after the bite (or none); None without a GPU.
fn asleep(bite: bool) -> Option<(u32, u32)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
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
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    for _ in 0..6 * hz {
        live.tick(dt, Input::default()).unwrap();
    }
    live.wait().unwrap();
    let rest = live.matter.sleep_reading().unwrap().regions;
    if bite {
        let (mid, top) = ((WALL + SANDBOX_W / 2) * d, (WALL + 80) * d);
        live.erase(mid - 3 * d, top - 10 * d, mid + 3 * d, top + 4 * d);
    }
    for _ in 0..2 {
        live.tick(dt, Input::default()).unwrap();
    }
    live.wait().unwrap();
    Some((rest, live.matter.sleep_reading().unwrap().regions))
}

#[test]
fn an_edit_wakes_what_it_touches_and_no_more() {
    let Some((rest, after)) = asleep(true) else { return };
    let (rest0, control) = asleep(false).unwrap();
    eprintln!("asleep at 6 s {rest} (control {rest0}); two ticks on, {after} with the bite, {control} without");
    assert!(rest > 50, "the island falls asleep: {rest} regions");
    assert_eq!(rest, rest0, "the control starts from the same state");
    assert!(after < control, "the bite wakes what it touches: {control} asleep without it, {after} with it");
    assert!(after * 10 >= control * 7, "the bite wakes its neighbourhood, not the island: {control} asleep without it, {after} with it");
}
