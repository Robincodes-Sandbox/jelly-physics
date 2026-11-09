//! The cost of the edit rects in pour.wgsl's leave passes (pixel-game-4#315), natively on the GPU path: a box of sand
//! at rest, and each tick none, a tank's three reactions (the footprint's and two stations' over it), or the tick's cap
//! of one-pixel impulse rects strewn over the whole bed, so that every particle is inside their bounds and tests them
//! all. The median of a tick's wall time with the GPU waited on, each case in turn, `ROUNDS` times over.
//! `cargo run --release -p jp-harness --example impulse_bench`; `SCALE=k` the world at x k (2.5).

use jp_gpu::{Input, Live};
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use std::time::Instant;

/// The bed, px from the box's inside corner.
const BED: (i32, i32, i32, i32) = (0, 0, 400, 150);
/// The tick's cap of rects (gpu live/edit.rs ERASE_RECTS).
const CAP: i32 = 1024;
const TICKS: usize = 120;

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() -> Result<(), String> {
    let k: f32 = env("SCALE", 2.5);
    let s = 0.015 * k;
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, s, s)?;
    sim.settings.settle_mode.enabled = false;
    let sand = sim.table.id("sand").ok_or("sand")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return Ok(());
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.place(WALL + BED.0, WALL + BED.1, WALL + BED.2, WALL + BED.3, sand.0);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    for _ in 0..(2 * sim.settings.tick_hz) {
        live.tick(dt, Input::default())?;
        live.wait()?;
    }
    let n = live.read_particles()?.len();
    let queue = |live: &mut Live, case: usize| match case {
        1 => {
            let y = WALL + BED.3 - 3;
            live.impulse(WALL + 100, y, WALL + 160, y + 4, 0.01, 0.0, 0);
            live.impulse(WALL + 105, y, WALL + 115, y + 4, 0.01, 0.0, 0);
            live.impulse(WALL + 145, y, WALL + 155, y + 4, 0.01, 0.0, 0);
        }
        2 => {
            for i in 0..CAP {
                let (x, y) = (WALL + BED.0 + (i * 37) % (BED.2 - BED.0), WALL + BED.1 + (i * 53) % (BED.3 - BED.1));
                live.impulse(x, y, x + 1, y + 1, 0.001, 0.0, 0);
            }
        }
        _ => {}
    };
    let names = ["none", "a tank's three", "1024 strewn"];
    let mut ms: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
    for _ in 0..env("ROUNDS", 3) {
        for (case, out) in ms.iter_mut().enumerate() {
            for _ in 0..TICKS {
                queue(&mut live, case);
                let t0 = Instant::now();
                live.tick(dt, Input::default())?;
                live.wait()?;
                out.push(t0.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
    println!("x{k}: {n} particles");
    for (name, v) in names.iter().zip(ms.iter_mut()) {
        v.sort_by(f64::total_cmp);
        println!("{name:>16}: median {:.3} ms a tick, p10 {:.3}, p90 {:.3}", v[v.len() / 2], v[v.len() / 10], v[v.len() * 9 / 10]);
    }
    Ok(())
}
