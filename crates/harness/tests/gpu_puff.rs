//! #166 round four, step 3: a puff into the GPU's air (a crater's fines, a muzzle's smoke, as soot). The soot put in
//! is the soot asked for, short only of rounding and of cells matter blocks; it is carried and conserved; a warm puff
//! rises and a cold one stays about where it was put.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::twin;

/// Soot in the air, kg, and its centroid height, m, from the cell field.
fn soot(live: &mut Live) -> (f64, f64) {
    live.wait().unwrap();
    let f = live.matter.air_field().unwrap();
    let (mut m, mut my) = (0.0f64, 0.0f64);
    for j in 0..f.ny {
        for i in 0..f.nx {
            let v = f64::from(f.soot_kg_m3[j * f.nx + i]);
            m += v;
            my += v * (j as f64 + 0.5) * f64::from(f.side_m);
        }
    }
    let r = live.matter.air().unwrap();
    (r.kg[2], if m > 0.0 { my / m } else { 0.0 })
}

#[test]
fn a_puff_goes_into_the_air_and_is_carried() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let s = sim.settings.pixel_size_m;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    // The rifle's fines off concrete and its smoke, as the crater table gives them (crates/play/tests/laws.rs).
    let cases = [("cold, fines", 1.22e-6f32, 0.0f32), ("warm, smoke", 0.45e-6, 90.0)];
    for (name, kg, heat_j) in cases {
        let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000) else { return };
        let (x, y) = ((v.x0 as f32 + 0.5 * v.w as f32) * s, (v.y0 as f32 + 0.7 * v.h as f32) * s);
        live.puff(x, y, 0.15, kg, heat_j);
        live.tick(dt, Input::default()).unwrap();
        let (k0, y0) = soot(&mut live);
        let put = live.matter.air().unwrap().puffed_kg;
        for _ in 0..(2 * sim.settings.tick_hz) {
            live.tick(dt, Input::default()).unwrap();
        }
        let (k2, y2) = soot(&mut live);
        println!(
            "{name}: asked {:.3} mg, put {:.3} mg, in the air {:.3} mg; after 2 s {:.3} mg; centroid {:.3} m from {:.3} m (put at {y:.3})",
            kg * 1e6,
            put * 1e6,
            k0 * 1e6,
            k2 * 1e6,
            y2,
            y0
        );
        assert!((put - f64::from(kg)).abs() < 0.15 * f64::from(kg), "{name}: the puff's soot went in");
        assert!((k0 - put).abs() < 0.01 * put, "{name}: what went in is in the air");
        assert!(k2 > 0.5 * k0, "{name}: not lost within 2 s (it leaves only through the box's open sides and top)");
        if heat_j > 0.0 {
            assert!(y2 > y0 + 0.02, "{name}: a warm puff rises");
        }
    }
}

/// A puff's initial disc overlaps a full-height wall: neither injection nor subsequent
/// advection/mixing may put a single soot unit in the wall or the chamber beyond it.
#[test]
fn impact_smoke_cannot_cross_a_wall_cell() {
    use jp_harness::look::ground_colours;
    use jp_sim::{Command, PixelRect};
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (mut sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let s = sim.settings.pixel_size_m;
    let wall_x = v.x0 + v.w as i32 / 2;
    let wall = PixelRect { x0: wall_x, x1: wall_x + 8, y0: v.y0, y1: v.y0 + v.h as i32 };
    let rock = sim.table.id("rock").unwrap();
    sim.edit(&Command::Fill { material: rock, rect: wall });
    let mut live = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000).expect("GPU available for wall law");
    live.show(&jp_harness::look::gpu_look(&sim, v));
    let colours = ground_colours(&sim, wall.x0, wall.y0, wall.x1, wall.y1);
    live.set_ground(wall.x0, wall.y0, 8, v.h, &colours);
    live.puff((wall_x - 4) as f32 * s, (v.y0 as f32 + 0.6 * v.h as f32) * s, 0.30, 1e-5, 10.0);
    for tick in 0..120 {
        live.tick(1.0 / sim.settings.tick_hz as f32, Input::default()).unwrap();
        live.wait().unwrap();
        let f = live.matter.air_field().unwrap();
        let mut left = 0.0;
        let mut beyond = 0.0;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let x = live.matter.origin_px.0 as f32 * s + (i as f32 + 0.5) * f.side_m;
                if x >= wall_x as f32 * s {
                    beyond += f.soot_kg_m3[j * f.nx + i];
                } else {
                    left += f.soot_kg_m3[j * f.nx + i];
                }
            }
        }
        assert_eq!(beyond, 0.0, "tick {tick}: no soot in or beyond the wall");
        assert!(left > 0.0, "a real puff was injected");
    }
}
