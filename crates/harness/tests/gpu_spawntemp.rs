//! pixel-game-4#198: the spawn temperature. Water placed at a set temperature takes that temperature, read back from
//! its enthalpy; past its boiling point it goes to steam through the normal heat tick, its mass kept.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::twin;

/// Water placed in a strip of air at `t` C: after a tick, each particle's temperature from its enthalpy.
fn spawned(t: f32) -> Option<Vec<f32>> {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let water = sim.table.id("water").unwrap();
    let mut live = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000).ok()?;
    live.set_spawn_temperature(Some(t));
    let (x0, y0) = (v.x0 + 40, v.y0 + 40);
    live.place(x0, y0, x0 + 12, y0 + 6, water.0);
    live.tick(dt, Input::default()).unwrap();
    let m = sim.table.get(water).unwrap();
    Some(live.read_heat().unwrap().iter().map(|&(h, _)| m.temperature_at(h)).collect())
}

#[test]
fn water_spawns_at_the_set_temperature() {
    for t in [20.0f32, 90.0, -5.0] {
        let Some(temps) = spawned(t) else { return };
        assert!(temps.len() >= 72, "{t} C: the strip is in ({} particles)", temps.len());
        let worst = temps.iter().map(|x| (x - t).abs()).fold(0.0, f32::max);
        println!("water at {t} C: {} particles, worst error {worst:.4} C", temps.len());
        assert!(worst < 0.5, "{t} C: every particle within 0.5 C of it, worst {worst}");
    }
}

#[test]
fn water_over_its_boiling_point_goes_to_steam_with_its_mass_kept() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let water = sim.table.id("water").unwrap();
    let pm = f64::from(sim.table.get(water).unwrap().pixel_mass_kg(sim.settings.pixel_size_m));
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    live.set_spawn_temperature(Some(150.0));
    let (x0, y0) = (v.x0 + 40, v.y0 + 40);
    // Two pixels deep: every particle has air beside it to boil into.
    live.place(x0, y0, x0 + 12, y0 + 2, water.0);
    let unit = f64::from(live.matter.mass_unit_kg());
    let whole = (pm / unit).round();
    let mut steam = 0.0;
    let mut left = (0usize, 0.0f64);
    for _ in 0..12 {
        live.tick(dt, Input::default()).unwrap();
        live.matter.collect_heat().unwrap();
        steam += live.matter.boiled_kg()[1];
        let heat = live.read_heat().unwrap();
        let w: f64 = heat.iter().map(|&(_, w)| f64::from(w & 0xff_ffff)).sum();
        left = (heat.len(), heat.len() as f64 * pm - w * unit);
    }
    // In whole mass units, which is how the solver counts. Each particle leaves once its whole pixel has boiled, and
    // the shader's count of them (cap / c, in f32) may differ from pm / unit by a unit in the last place of f32: so the
    // steam is a whole number of identical pixels, each within a unit of the pixel's mass.
    let units = ((steam + left.1) / unit).round();
    assert_eq!(left.0, 0, "all of it boiled off");
    assert!((steam / unit - units).abs() < 1e-3, "steam is a whole number of mass units");
    assert_eq!(units % 24.0, 0.0, "steam is 24 whole pixels' mass, none part-boiled: {units}");
    assert!((units / 24.0 - whole).abs() <= 1.0, "each pixel's mass came back as steam: {} against {whole} units", units / 24.0);
}
