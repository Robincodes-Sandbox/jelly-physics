//! ADR 0050 stage B: what an edit wakes. An island left alone falls largely asleep; a small bite erased from its summit
//! wakes the regions round the bite and leaves the rest asleep. The wake rectangles once read their margin from a
//! word that also carried the tick rate, so every rectangle grew by about 15000 px and any edit woke the whole world.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::{self, SceneId, SANDBOX_W, WALL};

#[test]
fn an_edit_wakes_what_it_touches_and_no_more() {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
    let d = scenes::sandbox_density(0.015);
    let (start, view) = flats::island(1, d, &sim.table, &sc);
    sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(400, 240, &sim.world, &sim.table, &sim.settings, 1000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU here: {e}");
            return;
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
    assert!(rest > 50, "the island falls asleep: {rest} regions");
    let (mid, top) = ((WALL + SANDBOX_W / 2) * d, (WALL + 80) * d);
    live.erase(mid - 3 * d, top - 10 * d, mid + 3 * d, top + 4 * d);
    for _ in 0..2 {
        live.tick(dt, Input::default()).unwrap();
    }
    live.wait().unwrap();
    let after = live.matter.sleep_reading().unwrap().regions;
    assert!(after < rest, "the bite wakes what it touches: {rest} asleep before, {after} after");
    assert!(after * 10 >= rest * 7, "the bite wakes its neighbourhood, not the island: {rest} asleep before, {after} after");
}
