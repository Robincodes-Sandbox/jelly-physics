#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::twin;

#[test]
fn particles_and_heat_follow_the_same_growing_and_shrinking_prefix() {
    let sandbox = twin::STARTS.iter().position(|&name| name == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 131_072) else { return };
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let water = sim.table.id("water").unwrap().0;
    let sand = sim.table.id("sand").unwrap().0;
    live.hold_matter = true;

    assert!(live.request_pore(0));
    live.wait().unwrap();
    let (label, parts, states, count) = live.take_snapshot_raw().unwrap();
    assert_eq!((label, parts.len(), states.len(), count), (0, 0, 0, 0));

    live.set_spawn_temperature(Some(45.0));
    live.place(24, 24, 30, 29, water);
    live.tick(dt, Input::default()).unwrap();
    assert!(live.request_particles(1));
    live.wait().unwrap();
    let (label, positions, materials, states) = live.take_particles_with_state().unwrap();
    assert_eq!((label, positions.len(), materials.len()), (1, 30, 30));
    assert!(states.is_none());

    live.set_spawn_temperature(Some(67.0));
    live.set_spawn_saturation(0.7);
    live.place(72, 24, 100, 44, sand);
    live.tick(dt, Input::default()).unwrap();
    assert!(live.request_pore(2));
    live.wait().unwrap();
    let (label, positions, materials, states) = live.take_particles_with_state().unwrap();
    let states = states.unwrap();
    assert_eq!((label, positions.len(), materials.len(), states.len()), (2, 590, 590, 590));
    let raw = live.read_heat().unwrap();
    assert_eq!(states, raw);
    let water_h = materials.iter().zip(&states).find(|((id, _), _)| *id == water).unwrap().1.0;
    let sand_h = materials.iter().zip(&states).find(|((id, _), _)| *id == sand).unwrap().1.0;
    assert_ne!(water_h, sand_h);

    // Reset while both the payload and speed/count readbacks can still be in flight.
    live.hold_matter = false;
    live.tick(dt, Input::default()).unwrap();
    assert!(live.request_pore(3));
    live.reset();
    assert!(live.request_pore(4));
    live.wait().unwrap();
    let (label, _, _, count) = live.take_snapshot_raw().unwrap();
    assert_eq!((label, count), (4, 0));

    live.place(48, 28, 56, 32, water);
    live.tick(dt, Input::default()).unwrap();
    assert!(live.request_pore(5));
    live.wait().unwrap();
    let (label, _, _, count) = live.take_snapshot_raw().unwrap();
    assert_eq!((label, count), (5, 32));
}
