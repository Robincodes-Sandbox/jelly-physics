//! `jp bench --gpu <geometry scale> <ticks>`: the scaled dam break on the GPU solver (ADR 0011), timed without
//! reading particles back, then read once to check every particle is finite and inside the tank, and hashed so two
//! runs on one device can be compared.

use jp_gpu::GpuMatter;
use jp_harness::run;
use std::process::ExitCode;
use std::time::Instant;

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let (k, ticks, mut sim, sc) = crate::bench_scene(a)?;
    let mut gpu: Option<GpuMatter> = None;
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
    }
    let mut g = gpu.ok_or("no ticks run")?;
    for (name, ms) in g.profile()? {
        println!("  {name:16} {ms:8.3} ms");
    }
    g.read_particles(&mut sim.world.particles)?;
    let p = &sim.world.particles;
    let s = sim.settings.pixel_size_m;
    let view = sc.view;
    let (w, h) = (view.w as f32 * s, view.h as f32 * s);
    let outside = (0..p.len()).filter(|&i| !(p.x_m[i].is_finite() && p.y_m[i].is_finite() && (0.0..w).contains(&p.x_m[i]) && (0.0..h).contains(&p.y_m[i]))).count();
    let n = ticks.saturating_sub(1).max(1) as f64;
    println!("adapter {}", g.adapter);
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
