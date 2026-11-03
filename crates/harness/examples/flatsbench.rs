//! `cargo run --release -p jp-harness --features gpu --example flatsbench [k] [load] [seconds]`: ADR 0050 stage A's
//! first measure. `k` sandboxes stacked in one world, `STRIDE` play pixels apart, on the live GPU path at the
//! viewer's canvas: a water column in the front flat (or in every flat with `load` = all) breaks while sand pours
//! into the front for the first half. Each second: substeps, ms a tick waited, the count. At the end the substep and
//! the picture timed on the GPU by phase, the grid and the dispatches, so k = 1 and k = 3 can be set side by side.
//! With `load` = island, the viewer's `?flats=k` instead: its islands, drawn as it draws them, the pour on the front.
//! It is drawn every tick, as the viewer does, and at each second drawn again with the picture's skip of hidden
//! pixels off, in the 3D look and as cards: the pixels that differ are counted, and the two frames and the difference
//! written to `target/flatsbench/` (`<look>-hide-<s>.png`, `-full-`, `-diff-`, differing pixels red). Non-zero on any.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_H, SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};
use std::time::Instant;

/// Play pixels from one flat's floor to the next: the sandbox's 228 rows and air, 128 cells of two pixels.
const STRIDE: i32 = 256;
const PROFILES: usize = 5;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let k: i32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 5);
    let all = a.get(2).is_some_and(|v| v == "all");
    let island = a.get(2).is_some_and(|v| v == "island");
    let secs: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(6);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let (water, sand) = (sim.table.id("water").ok_or("no water")?, sim.table.id("sand").ok_or("no sand")?);
    let d = jp_harness::scenes::sandbox_density(0.015);
    let (mut c, view) = if island { jp_harness::flats::island(k as u32, d, &sim.table, &sc) } else { (Vec::new(), sc.view) };
    for f in 0..if island { 0 } else { k } {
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
    let mut look = jp_harness::look::gpu_look(&sim, view);
    if island {
        jp_harness::flats::look(&mut look, k as u32, d, sc.view);
    }
    live.show(&look);
    if let Some(e) = live.failed() {
        return Err(e);
    }
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (nx, ny) = live.matter.grid();
    println!(
        "flats {k} load {} grid {nx} x {ny} cells",
        if island {
            "island"
        } else if all {
            "all"
        } else {
            "front"
        }
    );
    live.matter.profile()?;
    live.profile_view()?;
    let mut worst = (0.0f64, Vec::new(), Vec::new(), 0.0f64);
    let mut differing = 0;
    for sec in 0..secs {
        let input = Input { x: w as f32 * 0.6, y: h as f32 * 0.15, pour: sec < secs / 2, width_px: 64, material: sand.0, ..Input::default() };
        let t0 = Instant::now();
        let mut sub = 0;
        for _ in 0..hz {
            live.tick(dt, input)?;
            sub += live.substeps;
            if island {
                live.capture()?;
            }
        }
        if island {
            if std::env::var_os("SURF").is_some() {
                let s = live.surfaces()?;
                for f in 0..k as usize {
                    let vw = s.len() / 5;
                    let row: Vec<u32> = (0..vw).map(|x| s[f * vw + x][0]).collect();
                    let odd: Vec<(usize, u32, u32)> =
                        (1..vw - 1).filter(|&x| row[x].abs_diff(row[x - 1]).min(row[x].abs_diff(row[x + 1])) > 2).map(|x| (x, row[x - 1], row[x])).collect();
                    println!("     flat {f} of {vw} columns: {} outliers {:?}", odd.len(), &odd[..odd.len().min(24)]);
                }
            }
            differing += compare(&mut live, sec, "depth")?;
            live.set_depth_look(false);
            differing += compare(&mut live, sec, "cards")?;
            live.set_depth_look(true);
        }
        let np = live.read_particles()?.len();
        let ms = t0.elapsed().as_secs_f64() * 1e3 / f64::from(hz);
        let substeps = f64::from(sub) / f64::from(hz);
        if !live.vmax.is_finite() || live.vmax > 60.0 {
            return Err(format!("vmax {} m/s: stopping", live.vmax));
        }
        let step = least(|| live.matter.profile())?;
        let view = least(|| live.profile_view())?;
        if island {
            live.set_depth_look(false);
            let cards = least(|| live.profile_view())?;
            live.set_depth_look(true);
            println!("     view {:.3} ms in depth, {:.3} ms as cards", phase(&view, "view"), phase(&cards, "view"));
        }
        let gpu: f64 = live.matter.phase_names().iter().map(|n| substeps * phase(&step, n)).sum::<f64>() + phase(&view, "view");
        println!(
            "{sec:2} s {} np {np:6} sub {substeps:4.1} vmax {:5.2} wall {ms:6.2} ms gpu {gpu:6.2} ms",
            if input.pour { "pour" } else { "rest" },
            live.vmax
        );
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
    for (k, ms, _) in view.iter().skip(1) {
        println!("    {k:24} {ms:6.3} ms");
    }
    if differing > 0 {
        return Err(format!("{differing} pixels differ with the hidden pixels skipped"));
    }
    Ok(())
}

/// The frame with hidden pixels skipped against every pixel drawn, from the same matter: the pixels that differ.
fn compare(live: &mut Live, sec: u32, look: &str) -> Result<usize, String> {
    let (w, h, hide) = live.capture()?;
    live.set_hiding(false);
    let (_, _, full) = live.capture()?;
    live.set_hiding(true);
    let mut diff = full.clone();
    let mut n = 0;
    for (d, (a, b)) in diff.as_chunks_mut::<4>().0.iter_mut().zip(hide.as_chunks::<4>().0.iter().zip(full.as_chunks::<4>().0)) {
        if a == b {
            d[..3].iter_mut().for_each(|c| *c /= 3);
        } else {
            d.copy_from_slice(&[255, 40, 40, 255]);
            n += 1;
        }
    }
    let dir = std::path::Path::new("target/flatsbench");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (w, h) = (w as usize, h as usize);
    for (name, rgba) in [("hide", hide), ("full", full), ("diff", diff)] {
        jp_harness::media::png(&dir.join(format!("{look}-{name}-{sec}.png")), &jp_render::Image { w, h, rgba }, 1)?;
    }
    println!("     {look}: {n} of {} pixels differ with hidden pixels skipped", w * h);
    Ok(n)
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
