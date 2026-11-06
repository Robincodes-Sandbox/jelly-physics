//! pixel-game-4#245, ADR 0106: a shape placed on the live solver the way the viewer places it (`Live::place_shape`
//! through pour.wgsl), checked against the plan it came from: every grain in, the particles per pixel the packing
//! asked for, each particle's enthalpy the one its planned temperature gives (the heat total exact), and nothing
//! moving faster after the first tick than gravity alone makes it.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::twin;
use jp_sim::shape::{self, Gradient, Mask, Spec};
use std::collections::HashMap;

struct Placed {
    live: Live,
    plan: shape::Plan,
    s_m: f32,
    dt: f32,
    g: f32,
    row: jp_materials::Material,
}

/// A circle of `name`, radius 10 px, in the sandbox's air, packed and warmed per `spec`, placed and ticked once.
fn placed(name: &str, spec: Spec) -> Option<Placed> {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let id = sim.table.id(name).unwrap();
    let row = sim.table.get(id).unwrap().clone();
    let mut live = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 400_000).ok()?;
    let mask = Mask::circle((v.x0 + 60) as f32, (v.y0 + 60) as f32, 10.0);
    let open = shape::open(&sim.world, &mask);
    let s_m = sim.settings.pixel_size_m;
    let range = (sim.settings.heat.tool_min_c, sim.settings.heat.tool_max_c);
    let plan = shape::plan(&row, &open, &spec, s_m, range);
    let grains: Vec<[f32; 4]> = plan.grains.iter().map(|g| [g.x_m, g.y_m, g.dilation, g.temp_c.unwrap_or(f32::NAN)]).collect();
    assert_eq!(live.place_shape(&grains, id.0) as usize, grains.len(), "{name}: every grain queued");
    live.tick(dt, Input::default()).unwrap();
    Some(Placed { live, plan, s_m, dt, g: sim.settings.gravity_m_s2.abs(), row })
}

#[test]
fn a_dense_hot_core_sand_circle_lands_as_planned() {
    let spec = Spec { compact: Gradient::new(1.0, 0.0), temp_c: Some(Gradient::new(400.0, 20.0)) };
    let Some(p) = placed("sand", spec) else { return };
    let parts = p.live.read_particles_of().unwrap();
    let heat = p.live.read_heat().unwrap();
    assert_eq!(parts.len(), p.plan.grains.len(), "the particles are the plan's grains");
    assert!(p.plan.grains.len() > p.plan.per_px.iter().filter(|&&n| n > 0).count(), "packed: more particles than pixels");
    // Particles per pixel where they were placed: one tick of free fall moves a grain g dt^2, far under a pixel.
    let count = |xs: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut m: HashMap<(i32, i32), u32> = HashMap::new();
        for (x, y) in xs {
            *m.entry(((x / p.s_m).floor() as i32, (y / p.s_m).floor() as i32)).or_default() += 1;
        }
        m
    };
    let want = count(&mut p.plan.grains.iter().map(|g| (g.x_m, g.y_m)));
    let got = count(&mut parts.iter().map(|(q, _)| (q[0], q[1])));
    let moved = want.iter().filter(|(k, n)| got.get(k) != Some(n)).count();
    println!("sand circle: {} particles over {} px, {} px with another count after a tick", parts.len(), want.len(), moved);
    assert_eq!(moved, 0, "each pixel holds the particles its packing gave it");
    // Each particle's enthalpy is its planned temperature's; matched as sorted lists, since the order may change.
    let mut h_got: Vec<f64> = heat.iter().map(|&(h, _)| f64::from(h)).collect();
    let mut h_want: Vec<f64> = p.plan.grains.iter().map(|g| f64::from(shape::enthalpy_at(&p.row, g.temp_c.unwrap()))).collect();
    h_got.sort_by(f64::total_cmp);
    h_want.sort_by(f64::total_cmp);
    let worst = h_got.iter().zip(&h_want).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    let (sum_got, sum_want): (f64, f64) = (h_got.iter().sum(), h_want.iter().sum());
    let cp = f64::from(p.row.specific_heat_j_kg_k);
    println!("sand circle: heat {sum_got:.1} J/kg-particles against {sum_want:.1}, worst particle {:.4} C", worst / cp);
    // One tick of conduction moves heat between particles but not in total; the worst particle within 0.5 C of its own.
    assert!((sum_got - sum_want).abs() <= 1e-5 * sum_want.abs().max(1.0), "the heat total is the plan's");
    assert!(worst / cp < 0.5, "each particle within 0.5 C of its planned temperature, worst {:.3} C", worst / cp);
    // No spike at the spawn: after one tick nothing is faster than free fall makes it, with room for the contact
    // forces of a packed grain settling (twice).
    let vmax = parts.iter().map(|(q, _)| q[2].hypot(q[3])).fold(0.0f32, f32::max);
    println!("sand circle: fastest {vmax:.4} m/s after a tick, free fall {:.4}", p.g * p.dt);
    assert!(vmax <= 2.0 * p.g * p.dt, "no spike at the spawn: {vmax} m/s");
}

#[test]
fn a_shape_without_a_temperature_takes_the_spawn_temperature() {
    let Some(p) = placed("sand", Spec::default()) else { return };
    let heat = p.live.read_heat().unwrap();
    let t = p.row.temperature_c;
    let worst = heat.iter().map(|&(h, _)| (p.row.temperature_at(h) - t).abs()).fold(0.0, f32::max);
    println!("loose sand circle: {} particles at the row's {t} C, worst {worst:.4} C", heat.len());
    assert_eq!(heat.len(), p.plan.grains.len());
    assert!(worst < 0.5);
}
