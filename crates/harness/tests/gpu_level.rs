//! ADR 0032: the GPU solver holds water at its level as the CPU reference does. A column at rest at one particle a
//! pixel stays where it is, and one packed two to a pixel spreads up to the height its volume fills. The first failed
//! when FLIP's old field carried gravity on faces the walls had zeroed; the second at three correction iterations.

#![cfg(feature = "gpu")]

use jp_harness::run::{self, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, PixelRect};
use jp_world::Spawn;

/// 120 rows of water in the 400 px sandbox at 1.5 cm, from `rows` rows doubled when `packed`; the 95th percentile
/// height in pixels after `seconds`, or None without a GPU.
fn level(rows: i32, packed: bool, seconds: u32) -> Option<f32> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
    sim.settings.settle.enabled = false;
    let water = sim.table.id("water").unwrap();
    let mut cmds = run::commands_at(&sc, 0);
    cmds.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + 400, y1: WALL + rows } });
    sim.advance(&cmds);
    let s = sim.settings.pixel_size_m;
    if packed {
        let p = sim.world.particles.clone();
        for k in 0..p.len() {
            let (x_m, y_m) = (p.x_m[k] + 0.25 * s, p.y_m[k] + 0.25 * s);
            let e =
                Spawn { x_m, y_m, vx_m_s: 0.0, vy_m_s: 0.0, mass_kg: p.mass_kg[k], material: water, seed: 0, enthalpy_j_kg: p.enthalpy_j_kg[k], moisture: 0.0 };
            sim.world.particles.push(e);
        }
    }
    let mut gpu = None;
    let ticks = seconds * sim.settings.tick_hz;
    for t in 1..=ticks {
        let r = sim.advance_with(&[], |w, tb, st, dt| run::gpu_step(&mut gpu, w, tb, st, dt, t == ticks));
        if let Err(e) = r {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    }
    let mut y: Vec<f32> = sim.world.particles.y_m.iter().map(|v| v / s).collect();
    y.sort_by(f32::total_cmp);
    Some(y[y.len() * 95 / 100])
}

#[test]
fn water_at_rest_keeps_its_level() {
    // 95 percent of 120 rows above a 4 px floor.
    if let Some(l) = level(120, false, 10) {
        assert!((l - 118.5).abs() < 0.5, "95th percentile at {l:.1} px after 10 s, from 118.5");
    }
}

#[test]
fn packed_water_spreads_to_its_volume() {
    // 60 rows two to a pixel fill 120: the CPU reaches 118.0 in two seconds and stays.
    if let Some(l) = level(60, true, 6) {
        assert!(l > 117.0, "95th percentile at {l:.1} px after 6 s, short of 118");
    }
}
