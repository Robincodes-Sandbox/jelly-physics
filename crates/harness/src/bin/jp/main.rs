//! `jp report` runs every scene at the three candidate pixel sizes, writes contact sheets, side-by-side films and
//! public/report/index.html, and exits non-zero if anything outside the known list is WRONG.
//! `jp hash <scene index> <pixel size m> <ticks>` prints the state hash, for comparison with the wasm build.

use jp_harness::bands::Verdict;
use jp_harness::report::{self, Film, Page};
use jp_harness::run::{self, RunConfig};
use jp_harness::{
    media,
    scenes::{self, SceneId},
};
use std::path::PathBuf;

mod body_bench;
mod budget;
mod cases;
mod compare;
mod gpu_bench;
mod live;
mod materials_bench;
mod rigid_bench;
mod sandbox_bench;
mod scale_bench;
mod state;
mod twin;
use std::process::ExitCode;

const SIZES: [f32; 3] = [0.05, 0.1, 0.2];
const FILM_EVERY: u64 = 2;

/// (scene and check, reason). Shown as WRONG; kept out of the exit code.
const KNOWN: &[(&str, &str)] = &[];

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    let gpu = args.iter().any(|a| a == "--gpu");
    args.retain(|a| a != "--gpu");
    let result = match args.get(1).map(String::as_str) {
        Some("report") => report_all(),
        Some("hash") => hash(&args[2..]),
        Some("frame") => frame(&args[2..]),
        Some("film") => film(&args[2..]),
        Some("series") => series(&args[2..], gpu),
        Some("cases") => cases::run(&args[2..], gpu),
        Some("bench") if args.get(2).map(String::as_str) == Some("bodies") => body_bench::run(&args[3..]),
        Some("bench") if args.get(2).map(String::as_str) == Some("sandbox") => sandbox_bench::run(&args[3..]),
        Some("bench") if args.get(2).map(String::as_str) == Some("rigid") => rigid_bench::run(&args[3..]),
        Some("bench") if args.get(2).map(String::as_str) == Some("materials") => materials_bench::run(&args[3..]),
        Some("bench") if args.get(2).map(String::as_str) == Some("scale") => scale_bench::run(&args[3..]),
        Some("bench") if gpu => gpu_bench::run(&args[2..]),
        Some("bench") => bench(&args[2..]),
        Some("live") => live::run(&args[2..]),
        Some("state") => state::run(&args[2..]),
        Some("compare") => compare::run(&args[2..]),
        Some("twin") => twin::run(&args[2..]),
        Some("budget") => budget::run(&args[2..]),
        _ => Err("usage: jp report | hash | frame | film | series | cases | bench | live | state | compare | twin | budget, --gpu for series, bench and cases"
            .into()),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// `jp film <scene index> <pixel size m> <seconds> <out.mp4> <flip relax s,...> [upscale]`: the scene once per FLIP relaxation time,
/// stacked top to bottom in that order, at 30 frames a second of simulated time.
fn film(a: &[String]) -> Result<ExitCode, String> {
    let get = |i: usize| a.get(i).cloned().ok_or("missing argument".to_string());
    let scene = SceneId::from_index(get(0)?.parse().map_err(|e| format!("{e}"))?).ok_or("no such scene")?;
    let s: f32 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let secs: f64 = get(2)?.parse().map_err(|e| format!("{e}"))?;
    let blends: Vec<f32> = get(4)?.split(',').map(|x| x.parse().map_err(|e| format!("{e}"))).collect::<Result<_, String>>()?;
    let up: u32 = a.get(5).map(|x| x.parse().map_err(|e| format!("{e}"))).transpose()?.unwrap_or(3);
    let mut films: Vec<Vec<jp_render::Image>> = Vec::new();
    for b in &blends {
        let (mut sim, sc) = run::new_sim(scene, s)?;
        sim.settings.matter.flip_relax_s = *b;
        let mut frames = Vec::new();
        for tick in 0..sim.step().ticks(secs) {
            sim.advance(&run::commands_at(&sc, tick));
            if tick % FILM_EVERY == 0 {
                frames.push(jp_render::render(&sim.snapshot(), &sim.table, sc.view));
            }
        }
        films.push(frames);
    }
    let n = films.iter().map(Vec::len).min().unwrap_or(0);
    let frames: Vec<jp_render::Image> = (0..n).map(|i| media::stack(&films.iter().map(|f| &f[i]).collect::<Vec<_>>(), 4)).collect();
    media::mp4(&PathBuf::from(get(3)?), &frames, 30, up)?;
    Ok(ExitCode::SUCCESS)
}

/// `jp frame <scene index> <pixel size m> <seconds> <out.png>`: one rendered frame, for looking.
fn frame(a: &[String]) -> Result<ExitCode, String> {
    let get = |i: usize| a.get(i).cloned().ok_or("missing argument".to_string());
    let scene = SceneId::from_index(get(0)?.parse().map_err(|e| format!("{e}"))?).ok_or("no such scene")?;
    let s: f32 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let secs: f64 = get(2)?.parse().map_err(|e| format!("{e}"))?;
    let (mut sim, sc) = run::new_sim(scene, s)?;
    for tick in 0..sim.step().ticks(secs) {
        sim.advance(&run::commands_at(&sc, tick));
    }
    let img = jp_render::render(&sim.snapshot(), &sim.table, sc.view);
    media::png(&PathBuf::from(get(3)?), &img, 2)?;
    Ok(ExitCode::SUCCESS)
}

/// The dam break at 0.1 m with every length multiplied by the first argument; the second is the tick count.
pub(crate) fn bench_scene(a: &[String], pixel_size_m: f32) -> Result<(f32, u64, jp_sim::Sim, scenes::Scene), String> {
    let get = |i: usize| a.get(i).ok_or("missing argument".to_string());
    let k: f32 = get(0)?.parse().map_err(|e| format!("{e}"))?;
    let ticks: u64 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let sz = |x: i32| (x as f32 * k).round() as i32;
    let d = scenes::DAM;
    let g = scenes::DamGeometry { column_w: sz(d.column_w), column_h: sz(d.column_h), tank_w: sz(d.tank_w), tank_h: sz(d.tank_h) };
    let (sim, _) = run::new_sim(SceneId::DamBreak, pixel_size_m)?;
    let sc = scenes::dam(&sim.table, g);
    Ok((k, ticks, sim, sc))
}

/// `jp bench <geometry scale> <ticks> [last frame.png]`: the dam break at 0.1 m with every length multiplied, timed. Scale 2.33 is
/// about 50,000 particles, 5 about 230,000 (brief M1).
fn bench(a: &[String]) -> Result<ExitCode, String> {
    let (k, ticks, mut sim, sc) = bench_scene(a, 0.1)?;
    let (mut iters, mut substeps) = (0u64, 0u64);
    let start = std::time::Instant::now();
    for t in 0..ticks {
        let st = sim.advance(&run::commands_at(&sc, t));
        iters += u64::from(st.matter.pcg_iterations_max);
        substeps += u64::from(st.matter.substeps);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
    let snap = sim.snapshot();
    let sp = jp_harness::measures::holes(&snap.px, &snap.py, 2.0);
    println!("holes {:.4} spread {:.3} area per particle {:.3}", sp.holes, sp.spread, sp.area_per_particle);
    println!(
        "scale {k} particles {} ms/tick {ms:.2} substeps/tick {:.2} pcg iterations (max per tick, mean) {:.1} hash {:016x}",
        sim.world.particles.len(),
        substeps as f64 / ticks as f64,
        iters as f64 / ticks as f64,
        sim.hash()
    );
    if let Some(out) = a.get(2) {
        media::png(&PathBuf::from(out), &jp_render::render(&snap, &sim.table, sc.view), 1)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn hash(a: &[String]) -> Result<ExitCode, String> {
    let parse = |i: usize| a.get(i).ok_or("missing argument".to_string());
    let scene = SceneId::from_index(parse(0)?.parse().map_err(|e| format!("{e}"))?).ok_or("no such scene")?;
    let s: f32 = parse(1)?.parse().map_err(|e| format!("{e}"))?;
    let ticks: u64 = parse(2)?.parse().map_err(|e| format!("{e}"))?;
    let (mut sim, sc) = run::new_sim(scene, s)?;
    for t in 0..ticks {
        sim.advance(&run::commands_at(&sc, t));
    }
    println!("{:016x}", sim.hash());
    Ok(ExitCode::SUCCESS)
}

/// `jp series <scene index> <pixel size m> <every n ticks>`: the recorded series as text, for diagnosis.
fn series(a: &[String], gpu: bool) -> Result<ExitCode, String> {
    let get = |i: usize| a.get(i).cloned().ok_or("missing argument".to_string());
    let scene = SceneId::from_index(get(0)?.parse().map_err(|e| format!("{e}"))?).ok_or("no such scene")?;
    let s: f32 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let every: usize = get(2)?.parse().map_err(|e| format!("{e}"))?;
    let until_s = a.get(3).and_then(|v| v.parse().ok());
    let r = run::run(&RunConfig { scene, pixel_size_m: s, film_every: 0, until_s, gpu })?;
    println!("{}", r.series.names.join("\t"));
    for row in r.series.rows.iter().step_by(every.max(1)) {
        println!("{}", row.iter().map(|v| format!("{v:.4}")).collect::<Vec<_>>().join("\t"));
    }
    for b in &r.bands {
        println!("{:9} {} = {:.4} {} [{} .. {}]", b.verdict.label(), b.name, b.value, b.unit, b.lo, b.hi);
    }
    println!("{:.2} ms/tick", r.wall_ms_per_tick);
    Ok(ExitCode::SUCCESS)
}

fn commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn report_all() -> Result<ExitCode, String> {
    let dir = PathBuf::from("public/report");
    let media_dir = dir.join("media");
    std::fs::create_dir_all(&media_dir).map_err(|e| format!("{e}"))?;
    let mut runs = vec![];
    let mut films = vec![];
    for scene in SceneId::ALL {
        let mut frames = vec![];
        for s in SIZES {
            eprintln!("running {} at {s} m", scene.name());
            let r = run::run(&RunConfig { scene, pixel_size_m: s, film_every: FILM_EVERY, until_s: None, gpu: false })?;
            for (t, img) in &r.sheet {
                media::png(&media_dir.join(report::media_name(&r, *t)), img, 2)?;
            }
            frames.push(std::mem::take(&mut runs_film(&r)));
            runs.push(r);
        }
        let n = frames.iter().map(Vec::len).min().unwrap_or(0);
        let stacked: Vec<_> = (0..n).map(|i| media::stack(&frames.iter().map(|f| &f[i]).collect::<Vec<_>>(), 3)).collect();
        let file = format!("{}-scale.mp4", scene.name());
        media::mp4(&media_dir.join(&file), &stacked, 60 / FILM_EVERY as u32, 2)?;
        films.push(Film {
            title: format!("Scale spike: {}", scene.name()),
            file,
            caption: "Real time. Top to bottom: 0.05, 0.1, 0.2 m pixels. Same picture in pixels; only the pixel size changes, so the top world is 4 times smaller than the bottom one and moves 2 times faster.".into(),
        });
    }
    let page = Page { commit: commit(), physics_version: jp_sim::PHYSICS_VERSION, runs: &runs, films, known: KNOWN, notes: vec![] };
    std::fs::write(dir.join("index.html"), report::html(&page)).map_err(|e| format!("{e}"))?;
    let mut failing = false;
    for r in &runs {
        for b in &r.bands {
            let key = format!("{} {}: {}", r.scene.name(), r.pixel_size_m, b.name);
            eprintln!("{:9} {key} = {:.4} {} [{} .. {}]", b.verdict.label(), b.value, b.unit, b.lo, b.hi);
            if b.verdict == Verdict::Wrong && !KNOWN.iter().any(|(k, _)| *k == key) {
                failing = true;
            }
        }
        eprintln!(
            "          {} {}: {:.2} ms/tick, max substeps {}, max pcg {}",
            r.scene.name(),
            r.pixel_size_m,
            r.wall_ms_per_tick,
            r.max_substeps,
            r.max_pcg_iterations
        );
    }
    Ok(if failing { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

fn runs_film(r: &run::RunResult) -> Vec<jp_render::Image> {
    r.film.clone()
}
