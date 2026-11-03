//! `cargo run --release -p jp-harness --features gpu --example viewbench [fill_px] [seconds] [density]`: the sandbox
//! at 1.5 cm (or `density` pixels to each 1.5 cm, the viewer's pixel select) filled `fill_px` play pixels deep with water, on the live GPU path at the viewer's canvas size, timed each second: the ticks
//! alone (waited on), then the same ticks each followed by the picture (the view kernels and the draw, read back).
//! Substeps, vmax and the count beside each, so the solver's share and the picture's can be told apart.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{PLAY_PIXEL_M, SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};
use std::time::Instant;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let fill: i32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(110);
    let secs: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(6);
    let d: i32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PLAY_PIXEL_M / d as f32)?;
    let water = sim.table.id("water").ok_or("no water")?;
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL * d, y0: WALL * d, x1: (WALL + SANDBOX_W) * d, y1: (WALL + fill) * d } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000 * (d * d) as u32)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let still = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 64 * d as u32, rows: None, material: 0, ..Input::default() };
    for sec in 0..secs {
        // The first half pours a 64 px nozzle over the middle, as a drag would.
        let input = Input { x: w as f32 * 0.5, y: h as f32 * 0.15, pour: sec < secs / 2, ..still };
        let t0 = Instant::now();
        let mut sub = 0;
        for _ in 0..hz / 2 {
            live.tick(dt, input)?;
            sub += live.substeps;
        }
        let np = live.read_particles()?.len();
        let tick_ms = t0.elapsed().as_secs_f64() * 1e3 / f64::from(hz / 2);
        let t1 = Instant::now();
        for _ in 0..hz / 2 {
            live.tick(dt, input)?;
            sub += live.substeps;
            live.capture()?;
        }
        let both_ms = t1.elapsed().as_secs_f64() * 1e3 / f64::from(hz / 2);
        let t2 = Instant::now();
        for _ in 0..10 {
            live.tick(dt, input)?;
            live.read_particles()?;
        }
        let waited_ms = t2.elapsed().as_secs_f64() * 1e3 / 10.0;
        let t3 = Instant::now();
        for _ in 0..10 {
            live.capture()?;
        }
        let pic_ms = t3.elapsed().as_secs_f64() * 1e3 / 10.0;
        println!(
            "{sec:2} s {} np {np:6} sub/tick {:4.1} vmax {:5.2} tick {tick_ms:6.2} ms  tick+picture {both_ms:6.2} ms  tick waited {waited_ms:6.2}  picture alone {pic_ms:6.2}",
            if input.pour { "pour" } else { "rest" },
            f64::from(sub) / f64::from(hz),
            live.vmax
        );
    }
    Ok(())
}
