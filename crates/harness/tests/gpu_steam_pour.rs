//! pixel-game-4#252: the Twin Peaks steam pour. Poured through the live path (`Input` with the `steam` row's id), it
//! puts water vapour into the air's steam slot and makes no particles. The steam put in is the steam asked for, short
//! only of rounding and of cells matter blocks; it is in the air after the pour and counted apart from the soot.
//! A `[[case]]` cannot drive this: the case runner's `pour` spawns particles of a row on the CPU's rule.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live, Rows};
use jp_harness::twin;

#[test]
fn poured_steam_goes_into_the_air_and_makes_no_matter() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    let steam = sim.table.id("steam").expect("the steam row").0;
    let rows = Rows { x: v.x0 + (v.w / 2) as i32, y: v.y0 + (0.7 * v.h as f32) as i32, width: 4, rows_per_s: 30.0 };
    live.tick(dt, Input::default()).unwrap();
    let before = live.particles();
    let ticks = 2 * hz;
    let (mut put, mut asked) = (0.0f64, 0.0f64);
    for _ in 0..ticks {
        live.tick(dt, Input { rows: Some(rows), material: steam, ..Input::default() }).unwrap();
        put += live.matter.air().unwrap().puffed_steam_kg;
        asked += 0.006 * f64::from(dt);
    }
    live.tick(dt, Input::default()).unwrap();
    live.wait().unwrap();
    let r = live.matter.air().unwrap();
    let particles = live.particles() - before;
    println!(
        "asked {:.3} g, put {:.3} g, in the air {:.3} g, out {:.3} g, particles {particles}, soot put {}",
        asked * 1e3,
        put * 1e3,
        r.kg[3] * 1e3,
        r.out_kg[3] * 1e3,
        r.puffed_kg
    );
    assert!(put > 0.9 * asked && put < 1.1 * asked, "put {put} asked {asked}");
    assert!(r.kg[3] > 0.0, "no steam in the air");
    assert_eq!(particles, 0, "steam made matter");
}
