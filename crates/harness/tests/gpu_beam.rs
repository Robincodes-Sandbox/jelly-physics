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

/// Robin, 4 Nov (#111): at 10 MW over 150 mm into sand the temperature map did not change. The first cell went to the
/// heat pass's ceiling in a few ticks and the guard clipped the rest, 95 % of the beam. Now a cell takes what brings
/// it to the ceiling and the rest carries on along the ray, so the sand holds what it took and the warmed column's
/// mean rise is the heat over its capacity, P t eps / (rho c V).
#[test]
#[ignore = "WRONG since melting merged (3000 C ceiling, sand melts at 1700 C): 7.5 cm column, 70 kJ of 900 kJ clipped; pixel-game-4#111"]
fn a_beam_on_sand_heats_a_column_that_deepens_with_the_energy_and_clips_none() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let s = sim.settings.pixel_size_m;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let sand = sim.table.id("sand").unwrap();
    let row = sim.table.get(sand).unwrap().clone();
    let (x0, x1) = (v.x0, v.x0 + v.w as i32);
    let (y0, y1) = (v.y0 + 4, v.y0 + 44);
    live.place(x0, y0, x1, y1, sand.0);
    for _ in 0..hz {
        live.tick(dt, Input::default()).unwrap();
    }
    live.matter.collect_heat().unwrap();
    live.matter.take_beam_j();
    let read = |live: &Live| -> Vec<(f32, f32, f32)> {
        let p = live.read_particles_of().unwrap();
        let h = live.read_heat().unwrap();
        p.iter().zip(&h).filter(|((_, m), _)| *m == sand.0).map(|((q, _), (e, _))| (q[1], *e, row.temperature_at(*e))).collect()
    };
    let top = read(&live).iter().map(|t| t.0).fold(f32::MIN, f32::max);
    let kg = row.density_kg_m3 * s * s * s;
    let held = |r: &[(f32, f32, f32)]| r.iter().map(|t| f64::from(t.1) * f64::from(kg)).sum::<f64>();
    let h0 = held(&read(&live));
    // 10 MW over 150 mm, as the game hands it: ten rays a pixel apart, the slab's share s/d.
    let q = 1.0e7 * (s / 0.15) * dt / 10.0;
    let xm = 0.5 * (x0 + x1) as f32;
    let (mut asked, mut clip) = (0.0f64, 0.0f64);
    for _ in 0..hz {
        for k in 0..10 {
            live.beam((xm + k as f32 - 4.5) * s, top + 0.5 * s, [0.0, -1.0], q);
            asked += f64::from(q);
        }
        live.tick(dt, Input::default()).unwrap();
        live.matter.collect_heat().unwrap();
        clip += live.matter.heat_clamp_j()[0];
    }
    let took = live.matter.take_beam_j();
    let r = read(&live);
    let lit: Vec<_> = r.iter().filter(|t| t.2 > 100.0).collect();
    let want = took / (f64::from(row.density_kg_m3 * row.specific_heat_j_kg_k) * lit.len() as f64 * f64::from(s * s * s));
    let rise = lit.iter().map(|t| f64::from(t.2) - 20.0).sum::<f64>() / lit.len().max(1) as f64;
    let deep = lit.iter().map(|t| top - t.0).fold(0.0f32, f32::max);
    println!(
        "took {took:.0} J of {:.0} asked x eps; sand holds {:.0} J; guard {clip:.0} J; {} lit, {:.1} cm deep; rise {rise:.0} K against {want:.0} K",
        asked * f64::from(row.emissivity),
        held(&r) - h0,
        lit.len(),
        deep * 100.0
    );
    assert!((took / (asked * f64::from(row.emissivity)) - 1.0).abs() < 0.01, "the sand took its absorptance's share");
    assert!(clip < 0.01 * took, "the guard clips next to nothing");
    assert!(((held(&r) - h0) / took - 1.0).abs() < 0.02, "the sand holds what it took");
    assert!((rise / want - 1.0).abs() < 0.03, "the lit column's rise is its heat over its capacity");
    assert!(deep > 0.1, "the column deepens past the surface layer");
}
