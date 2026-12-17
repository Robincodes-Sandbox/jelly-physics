//! #502. Phase retirement must be independent of dispatch order and buffer compaction.
#![cfg(feature = "gpu")]
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

#[test]
fn freezing_keeps_the_same_glass_pixels_after_reordering() {
    let (mut sim, scene) = new_sim(SceneId::Sandbox, 0.0375).unwrap();
    sim.advance_with(&commands_at(&scene, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let melt = sim.table.id("molten glass").unwrap().0;
    let glass = sim.table.id("glass").unwrap().0;
    let mut baseline: Vec<(i32, i32)> = vec![];
    for reverse in [false, true] {
        let mut live = match Live::headless(408, 224, &sim.world, &sim.table, &sim.settings, 8192) {
            Ok(live) => live,
            Err(e) if e.contains("no GPU adapter") => {
                eprintln!("No GPU, skipped: {e}");
                return;
            }
            Err(e) => panic!("Live initialisation: {e}"),
        };
        live.show(&jp_harness::look::gpu_look(&sim, scene.view));
        // 64 columns, 64 rows. Same cold melt, only the slot order differs.
        live.set_spawn_temperature(Some(20.0));
        for i in 0..64 {
            let x = 48 + if reverse { 63 - i } else { i };
            live.place(x, 24, x + 1, 88, melt);
        }
        live.tick(1.0 / 60.0, Input::default()).unwrap();
        let mut pixels = live
            .read_particles_of()
            .unwrap()
            .into_iter()
            .map(|(p, m)| {
                assert_eq!(m, glass);
                ((p[0] / 0.0375).floor() as i32, (p[1] / 0.0375).floor() as i32)
            })
            .collect::<Vec<_>>();
        pixels.sort_unstable();
        println!("reverse={reverse}, {} retained", pixels.len());
        assert_eq!(pixels.len(), 3850); // 4096 * 2350 / 2500 rounded
        if reverse {
            let diff = pixels.iter().filter(|xy| baseline.binary_search(xy).is_err()).count();
            assert_eq!(diff, 0, "different surviving pixels after phase change");
            assert!(pixels == baseline, "different multiplicity at a shared pixel");
        } else {
            baseline = pixels;
        }
    }
}
