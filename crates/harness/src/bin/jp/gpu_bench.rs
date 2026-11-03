//! `jp bench --gpu <geometry scale> <ticks>`: the scaled dam break on the GPU solver (ADR 0011), timed without
//! reading particles back, then read once to check every particle is finite and inside the tank, and hashed so two
//! runs on one device can be compared. With `<out.mp4> <every n ticks>` after the tick count it also films the run,
//! reading particles back outside the timing and averaging the picture down to at most 1920 pixels wide.

use jp_gpu::GpuMatter;
use jp_harness::run;
use jp_render::Image;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let (k, ticks, mut sim, sc) = crate::bench_scene(a, 0.1)?;
    let mut gpu: Option<GpuMatter> = None;
    let film: Option<(PathBuf, u64)> = match (a.get(2), a.get(3)) {
        (Some(out), Some(every)) => Some((PathBuf::from(out), every.parse().map_err(|e| format!("{e}"))?)),
        _ => None,
    };
    let mut frames = Vec::new();
    let (mut substeps, mut timed_s, mut build_s) = (0u64, 0.0f64, 0.0f64);
    for t in 0..ticks {
        let t0 = Instant::now();
        let st = sim.advance_with(&run::commands_at(&sc, t), |w, table, settings, dt| run::gpu_step(&mut gpu, w, table, settings, dt, false))?;
        if t == 0 {
            build_s = t0.elapsed().as_secs_f64();
        } else {
            timed_s += t0.elapsed().as_secs_f64();
            substeps += u64::from(st.matter.substeps);
        }
        if let (Some((_, every)), Some(g)) = (&film, &gpu)
            && t % every.max(&1) == 0
        {
            g.read_particles(&mut sim.world.particles)?;
            frames.push(shrink(&jp_render::render(&sim.snapshot(), &sim.table, sc.view), 1920));
        }
    }
    if let Some((out, _)) = &film {
        jp_harness::media::mp4(out, &frames, 30, 1)?;
    }
    let mut g = gpu.ok_or("no ticks run")?;
    for (name, ms, count) in g.profile()? {
        println!("  {name:24} {ms:8.3} ms {count:5}");
    }
    g.read_particles(&mut sim.world.particles)?;
    let p = &sim.world.particles;
    let s = sim.settings.pixel_size_m;
    let view = sc.view;
    let (w, h) = (view.w as f32 * s, view.h as f32 * s);
    let outside =
        (0..p.len()).filter(|&i| !(p.x_m[i].is_finite() && p.y_m[i].is_finite() && (0.0..w).contains(&p.x_m[i]) && (0.0..h).contains(&p.y_m[i]))).count();
    let n = ticks.saturating_sub(1).max(1) as f64;
    let snap = sim.snapshot();
    let sp = jp_harness::measures::holes(&snap.px, &snap.py, 2.0);
    println!("adapter {}", g.adapter);
    println!("holes {:.4} spread {:.3} area per particle {:.3}", sp.holes, sp.spread, sp.area_per_particle);
    println!(
        "scale {k} particles {} cells {}x{} levels {} dispatches/substep {} first tick {:.0} ms",
        g.particles(),
        g.cells.0,
        g.cells.1,
        g.levels,
        g.dispatches_per_substep(),
        build_s * 1000.0
    );
    println!(
        "ms/tick {:.2} substeps/tick {:.2} ms/substep {:.3} outside tank {outside} hash {:016x}",
        1000.0 * timed_s / n,
        substeps as f64 / n,
        1000.0 * timed_s / substeps.max(1) as f64,
        sim.hash()
    );
    Ok(if outside == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Box-averages `img` by the smallest whole factor that brings it to at most `max_w` wide (even sizes, for video).
fn shrink(img: &Image, max_w: usize) -> Image {
    let f = img.w.div_ceil(max_w).max(1);
    let (w, h) = ((img.w / f) & !1, (img.h / f) & !1);
    let mut out = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for yy in 0..f {
                for xx in 0..f {
                    let i = ((y * f + yy) * img.w + x * f + xx) * 4;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(img.rgba[i + c]);
                    }
                }
            }
            let o = (y * w + x) * 4;
            for (d, s) in out.rgba[o..o + 3].iter_mut().zip(sum) {
                *d = (s / (f * f) as u32) as u8;
            }
        }
    }
    out
}
