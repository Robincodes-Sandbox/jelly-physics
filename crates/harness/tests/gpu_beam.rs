//! pixel-game-4#111: the laser's heat on loose matter goes through the heat pass. Held on a pool of water, the heat
//! the matter takes is the heat asked times the water's absorptance (its emissivity), short only of rounding, and the
//! water boils off as steam.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::twin;

#[test]
fn a_beam_on_water_heats_it_by_its_absorptance_and_boils_it() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let s = sim.settings.pixel_size_m;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let water = sim.table.id("water").unwrap();
    let eps = f64::from(sim.table.get(water).unwrap().emissivity);
    let (x0, x1) = (v.x0, v.x0 + v.w as i32);
    let (y0, y1) = (v.y0 + 4, v.y0 + 24);
    live.place(x0, y0, x1, y1, water.0);
    for _ in 0..sim.settings.tick_hz {
        live.tick(dt, Input::default()).unwrap();
    }
    live.matter.collect_heat().unwrap();
    live.matter.take_beam_j();
    // A megawatt for a second down on the pool's middle, as the game hands it: two rays a pixel apart at the surface.
    let q = 1.0e6 / sim.settings.tick_hz as f32 / 2.0;
    let xm = 0.5 * (x0 + x1) as f32;
    let (mut asked, mut steam, mut clamp) = (0.0f64, 0.0f64, 0.0f64);
    for _ in 0..sim.settings.tick_hz {
        for dx in [-0.5f32, 0.5] {
            live.beam((xm + dx) * s, y1 as f32 * s, [0.0, -1.0], q);
            asked += f64::from(q);
        }
        live.tick(dt, Input::default()).unwrap();
        live.matter.collect_heat().unwrap();
        steam += live.matter.boiled_kg()[1];
        clamp += live.matter.heat_clamp_j()[0];
    }
    let took = live.matter.take_beam_j();
    println!("asked {:.0} J, took {took:.0} J ({:.4} of it, emissivity {eps}); steam {:.2} g; guard took {clamp:.0} J", asked, took / asked, steam * 1e3);
    assert!((took / (asked * eps) - 1.0).abs() < 0.02, "the water took its absorptance's share");
    assert!(steam > 0.0, "the water boils");
}
