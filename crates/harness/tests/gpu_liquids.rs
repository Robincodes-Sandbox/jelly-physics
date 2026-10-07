//! ADR 0037: liquids of several densities on the GPU solver. A block of oil at the floor of a tank rises and floats;
//! one of brine at the surface sinks. The CPU reference, which already weighs its projection by density and slips
//! particles through mixed cells, runs the same worlds as the yardstick, on the way and at the end.

#![cfg(feature = "gpu")]

use jp_harness::run::{self, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::{Command, PixelRect};

/// Water 80 rows deep across the 400 px sandbox at 1.5 cm with a 60 by 30 px block of `blob` in the middle, at the
/// floor when `low`, else at the surface; run `seconds`: the blob's mean height in pixels above the floor at the end
/// of each second, and the particle count before and after. None without a GPU.
fn blob(blob: &str, low: bool, seconds: u32, gpu: bool) -> Option<(Vec<f32>, usize, usize)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015).unwrap();
    sim.settings.settle.enabled = false;
    let (water, other) = (sim.table.id("water").unwrap(), sim.table.id(blob).unwrap());
    let (x0, x1, y0) = (WALL + 170, WALL + 230, if low { WALL } else { WALL + 50 });
    let fill = |material, x0, y0, x1, y1| Command::Fill { material, rect: PixelRect { x0, y0, x1, y1 } };
    let mut cmds = run::commands_at(&sc, 0);
    cmds.push(fill(water, WALL, WALL, x0, WALL + 80));
    cmds.push(fill(water, x1, WALL, WALL + 400, WALL + 80));
    cmds.push(fill(other, x0, y0, x1, y0 + 30));
    cmds.push(fill(water, x0, if low { y0 + 30 } else { WALL }, x1, if low { WALL + 80 } else { y0 }));
    sim.advance(&cmds);
    let n0 = sim.world.particles.len();
    let mut solver = None;
    let hz = sim.settings.tick_hz;
    let s = sim.settings.pixel_size_m;
    let mut heights = Vec::new();
    for t in 1..=seconds * hz {
        if gpu {
            let r = sim.advance_with(&[], |w, tb, st, dt| run::gpu_step(&mut solver, w, tb, st, dt, t % hz == 0));
            if let Err(e) = r {
                eprintln!("no GPU solver here: {e}");
                return None;
            }
        } else {
            sim.advance(&[]);
        }
        if t % hz == 0 {
            let p = &sim.world.particles;
            let ys: Vec<f32> = (0..p.len()).filter(|&k| p.material[k] == other.0).map(|k| p.y_m[k] / s - WALL as f32).collect();
            heights.push(ys.iter().sum::<f32>() / ys.len().max(1) as f32);
        }
    }
    Some((heights, n0, sim.world.particles.len()))
}

/// Laid at 15 px (low) or 65 px, the blob ends above 60 px (oil, which floats) or below 20 px (brine, which sinks),
/// and its mean height on the GPU is within 3 px of the CPU's at 2 s, on its way, and at 10 s.
fn judge(name: &str, low: bool) {
    let Some((gpu, n0, n1)) = blob(name, low, 10, true) else { return };
    let (cpu, _, _) = blob(name, low, 10, false).unwrap();
    eprintln!("{name} blob laid at {} px, mean height each second:\n gpu {gpu:.1?}\n cpu {cpu:.1?}", if low { 15 } else { 65 });
    assert_eq!(n0, n1, "particles lost");
    let end = gpu[9];
    if low {
        assert!(end > 60.0, "{name} at {end:.1} px has not risen above 60");
    } else {
        assert!(end < 20.0, "{name} at {end:.1} px has not sunk below 20");
    }
    for t in [1, 9] {
        assert!((gpu[t] - cpu[t]).abs() < 3.0, "{name} at {} s: {:.1} px on the GPU, {:.1} on the CPU", t + 1, gpu[t], cpu[t]);
    }
}

#[test]
fn oil_at_the_floor_floats_up() {
    judge("oil", true);
}

#[test]
fn brine_at_the_surface_sinks() {
    judge("brine", false);
}
