//! `jp report` runs every scene at the three candidate pixel sizes, writes contact sheets, side-by-side films and
//! public/report/index.html, and exits non-zero if anything outside the known list is WRONG.
//! `jp hash <scene index> <pixel size m> <ticks>` prints the state hash, for comparison with the wasm build.

use jp_harness::bands::Verdict;
use jp_harness::report::{self, Film, Page};
use jp_harness::run::{self, RunConfig};
use jp_harness::{media, scenes::SceneId};
use std::path::PathBuf;
use std::process::ExitCode;

const SIZES: [f32; 3] = [0.05, 0.1, 0.2];
const FILM_EVERY: u64 = 2;

/// (scene and check, reason). Shown as WRONG; kept out of the exit code.
const KNOWN: &[(&str, &str)] = &[];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("report") => report_all(),
        Some("hash") => hash(&args[2..]),
        Some("frame") => frame(&args[2..]),
        Some("series") => series(&args[2..]),
        _ => Err("usage: jp report | jp hash <scene index> <pixel size m> <ticks>".into()),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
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
fn series(a: &[String]) -> Result<ExitCode, String> {
    let get = |i: usize| a.get(i).cloned().ok_or("missing argument".to_string());
    let scene = SceneId::from_index(get(0)?.parse().map_err(|e| format!("{e}"))?).ok_or("no such scene")?;
    let s: f32 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let every: usize = get(2)?.parse().map_err(|e| format!("{e}"))?;
    let until_s = a.get(3).and_then(|v| v.parse().ok());
    let r = run::run(&RunConfig { scene, pixel_size_m: s, film_every: 0, until_s })?;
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
            let r = run::run(&RunConfig { scene, pixel_size_m: s, film_every: FILM_EVERY, until_s: None })?;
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
        eprintln!("          {} {}: {:.2} ms/tick, max substeps {}, max pcg {}", r.scene.name(), r.pixel_size_m, r.wall_ms_per_tick, r.max_substeps, r.max_pcg_iterations);
    }
    Ok(if failing { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

fn runs_film(r: &run::RunResult) -> Vec<jp_render::Image> {
    r.film.clone()
}
