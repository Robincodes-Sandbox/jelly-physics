//! `cargo run --release -p jp-harness --features gpu --example flatsbench [k] [load] [seconds]`: ADR 0050 stage A's
//! first measure. `k` sandboxes stacked in one world, `STRIDE` play pixels apart, on the live GPU path at the
//! viewer's canvas: a water column in the front flat (or in every flat with `load` = all) breaks while sand pours
//! into the front for the first half. Each second: substeps, ms a tick waited, the count. At the end the substep and
//! the picture timed on the GPU by phase, the grid and the dispatches, so k = 1 and k = 3 can be set side by side.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, SANDBOX_H, SANDBOX_W, WALL};
use jp_sim::{Command, PixelRect};
use std::time::Instant;

/// Play pixels from one flat's floor to the next: the sandbox's 228 rows and air, 128 cells of two pixels.
const STRIDE: i32 = 256;
const PROFILES: usize = 5;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let k: i32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 5);
    let all = a.get(2).is_some_and(|v| v == "all");
    let secs: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(6);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let (water, sand) = (sim.table.id("water").ok_or("no water")?, sim.table.id("sand").ok_or("no sand")?);
    let mut c = Vec::new();
    for f in 0..k {
        let up = f * STRIDE;
        for cmd in commands_at(&sc, 0) {
            if let Command::Fill { material, rect } = cmd {
                c.push(Command::Fill { material, rect: PixelRect { y0: rect.y0 + up, y1: rect.y1 + up, ..rect } });
            }
        }
        if f == 0 || all {
            c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL + up, x1: WALL + SANDBOX_W / 3, y1: WALL + SANDBOX_H / 2 + up } });
        }
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (nx, ny) = live.matter.grid();
    println!("flats {k} load {} grid {nx} x {ny} cells", if all { "all" } else { "front" });
    live.matter.profile()?;
    live.profile_view()?;
    let mut worst = (0.0f64, Vec::new(), Vec::new(), 0.0f64);
    for sec in 0..secs {
        let input = Input { x: w as f32 * 0.6, y: h as f32 * 0.15, pour: sec < secs / 2, width_px: 64, material: sand.0, ..Input::default() };
        let t0 = Instant::now();
        let mut sub = 0;
        for _ in 0..hz {
            live.tick(dt, input)?;
            sub += live.substeps;
        }
        let np = live.read_particles()?.len();
        let ms = t0.elapsed().as_secs_f64() * 1e3 / f64::from(hz);
        let substeps = f64::from(sub) / f64::from(hz);
        if !live.vmax.is_finite() || live.vmax > 60.0 {
            return Err(format!("vmax {} m/s: stopping", live.vmax));
        }
        let step = least(|| live.matter.profile())?;
        let view = least(|| live.profile_view())?;
        let gpu: f64 = live.matter.phase_names().iter().map(|n| substeps * phase(&step, n)).sum::<f64>() + phase(&view, "view");
        println!("{sec:2} s {} np {np:6} sub {substeps:4.1} vmax {:5.2} wall {ms:6.2} ms gpu {gpu:6.2} ms", if input.pour { "pour" } else { "rest" }, live.vmax);
        if gpu > worst.0 {
            worst = (gpu, step, view, substeps);
        }
    }
    let (gpu, step, view, substeps) = worst;
    println!("worst second: gpu {gpu:.2} ms a tick at {substeps:.1} substeps, {} dispatches a substep", live.matter.dispatches_per_substep());
    for n in live.matter.phase_names() {
        println!("  {n:12} {:6.3} ms", substeps * phase(&step, n));
    }
    println!("  {:12} {:6.3} ms", "view", phase(&view, "view"));
    Ok(())
}

/// The least of `PROFILES` readings, phase by phase: another tab on the GPU only ever adds time.
fn least(mut f: impl FnMut() -> Result<Vec<(String, f64, usize)>, String>) -> Result<Vec<(String, f64, usize)>, String> {
    let mut out = f()?;
    for _ in 1..PROFILES {
        for (o, n) in out.iter_mut().zip(f()?) {
            if o.0 == n.0 {
                o.1 = o.1.min(n.1);
            }
        }
    }
    Ok(out)
}

fn phase(profile: &[(String, f64, usize)], name: &str) -> f64 {
    profile.iter().find(|e| e.0 == name).map_or(0.0, |e| e.1)
}
