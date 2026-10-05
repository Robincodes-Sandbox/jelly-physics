//! ADR 0004: the same scene run twice gives the same hash on every tick.

use jp_harness::run::{RunConfig, run};
use jp_harness::scenes::SceneId;

#[test]
fn every_scene_runs_twice_identically() {
    for scene in SceneId::ALL {
        let cfg = RunConfig { scene, pixel_size_m: 0.2, film_every: 0, until_s: Some(2.0), gpu: false };
        let a = run(&cfg).unwrap().hashes;
        let b = run(&cfg).unwrap().hashes;
        assert!(a.len() >= 100, "{}: only {} ticks", scene.name(), a.len());
        if let Some(t) = a.iter().zip(&b).position(|(x, y)| x != y) {
            panic!("{}: hashes part at tick {t}", scene.name());
        }
    }
}
