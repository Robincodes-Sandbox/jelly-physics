//! `jp cases [filter ...] [--gpu] [--jobs n] [--set key=value ...] [--scale k] [--print [series,...]] [--dump <s> <file.csv>]`
//!
//! Runs every case whose id or category contains a filter (all when none), on n threads (default: all cores; pass 1
//! when timing matters), writes `public/cases/data/`, appends `tests/history/cases.jsonl` and prints each verdict
//! with its change since the last run. `--set` overrides a parameter in every selected case; `--gpu` steps the matter on the GPU solver. A flats case
//! (ADR 0059) runs on the live GPU path with or without it, one at a time. `--print` writes the
//! series as text; `--dump` writes every particle at a time to CSV, for looking at one moment closely; for a flats case, every
//! column of every flat, the particles' top beside the look's words. `--scale k` runs every case with its pixel k times
//! as many metres, the same pixels (pixel-game-4#218, the world scale); ids get "/xk". `--froude` with it also runs the
//! case on Froude's clock, so a gravity-driven case can be set beside its x1 run pixel for pixel: every time (`seconds`,
//! `at`, `for_s`, the expectations' windows) sqrt(k) times as long, launch speeds sqrt(k) times as fast, spins and spout
//! rows a second sqrt(k) times as slow; ids get "/xkf". Bands in pixels a second are left as they are.

use jp_harness::case::{self, out, run};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn commit() -> String {
    let out = std::process::Command::new("git").args(["describe", "--always", "--dirty"]).current_dir(root()).output();
    out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "unknown".into())
}

/// Froude's rule for a case k times the size (pixel-game-4#218): times and speeds go as sqrt(k), so the same pixels
/// move the same way.
fn froude_clock(c: &mut case::Case, k: f32) {
    let t = f64::from(k).sqrt();
    c.seconds *= t;
    for a in &mut c.actions {
        a.at *= t;
        let held = a.pour.is_some() || a.push.is_some() || a.warm.is_some() || a.light.is_some() || a.pilot.is_some();
        if held || a.for_s.is_some() {
            a.for_s = Some(a.for_s.unwrap_or(1.0) * t);
        }
        if a.pour.is_some() {
            a.rows_per_s = Some(a.rows_per_s.unwrap_or(30.0) / t as f32);
        }
        if let Some(v) = &mut a.v {
            *v = v.map(|x| x * t as f32);
        }
        if let Some(w) = &mut a.spin {
            *w /= t as f32;
        }
    }
    for e in &mut c.expect {
        e.from = e.from.map(|x| x * t);
        e.to = e.to.map(|x| x * t);
    }
}

pub fn run(args: &[String], gpu: bool) -> Result<std::process::ExitCode, String> {
    let mut filters = Vec::new();
    let mut jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut sets = Vec::new();
    let mut print: Option<Vec<String>> = None;
    let mut dump: Option<(f64, String)> = None;
    let mut scale: Option<f32> = None;
    let mut froude = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--jobs" => {
                i += 1;
                jobs = args.get(i).and_then(|v| v.parse().ok()).ok_or("--jobs n")?;
            }
            "--set" => {
                i += 1;
                let (k, v) = args.get(i).and_then(|a| a.split_once('=')).ok_or("--set key=value")?;
                let value: toml::Value = toml::from_str::<toml::Table>(&format!("v = {v}"))
                    .ok()
                    .and_then(|t| t.get("v").cloned())
                    .unwrap_or_else(|| toml::Value::String(v.to_string()));
                sets.push((k.to_string(), value));
            }
            "--scale" => {
                i += 1;
                scale = Some(args.get(i).and_then(|v| v.parse().ok()).filter(|k: &f32| *k > 0.0).ok_or("--scale k")?);
            }
            "--froude" => froude = true,
            "--print" => {
                let list = args.get(i + 1).filter(|a| !a.starts_with("--"));
                print = Some(list.map(|l| l.split(',').map(str::to_string).collect()).unwrap_or_default());
                if list.is_some() {
                    i += 1;
                }
            }
            "--dump" => {
                let t = args.get(i + 1).and_then(|v| v.parse().ok()).ok_or("--dump <s> <file>")?;
                dump = Some((t, args.get(i + 2).cloned().ok_or("--dump <s> <file>")?));
                i += 2;
            }
            f => filters.push(f.to_string()),
        }
        i += 1;
    }
    let all = case::load(&root().join("data/cases"))?;
    let mut chosen: Vec<case::Case> =
        all.iter().filter(|c| filters.is_empty() || filters.iter().any(|f| c.id.contains(f.as_str()) || c.category == *f)).cloned().collect();
    let gpu_only = chosen.iter().filter(|c| c.gpu_only && !gpu).count();
    chosen.retain(|c| gpu || !c.gpu_only);
    if chosen.is_empty() {
        return Err(format!("no case matches {filters:?}{}", if gpu_only > 0 { " on the CPU: those are --gpu only" } else { "" }));
    }
    for c in &mut chosen {
        for (k, v) in &sets {
            c.set.insert(k.clone(), v.clone());
        }
        if let Some(k) = scale {
            c.pixel_m *= k;
            c.scale = k;
            c.id.push_str(&format!("/x{k}{}", if froude { "f" } else { "" }));
            if froude {
                froude_clock(c, k);
            }
        }
        // A flats case is on the live GPU path either way (ADR 0059): its id stays.
        if gpu && c.flats.is_none() {
            c.gpu = true;
            c.id.push_str("/gpu");
        }
    }
    if let Some((t, file)) = dump {
        return dump_at(&chosen[0], t, &file).map(|_| std::process::ExitCode::SUCCESS);
    }
    let dir = root().join("public/cases/data");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let hist_path = root().join("tests/history/cases.jsonl");
    let history: Vec<String> = std::fs::read_to_string(&hist_path).unwrap_or_default().lines().map(str::to_string).collect();
    let commit = commit();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Result<run::CaseRun, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..jobs.min(chosen.len()) {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(c) = chosen.get(k) else { break };
                    let r = run::run(c);
                    if let Ok(mut v) = results.lock() {
                        v.push((k, r));
                    }
                }
            });
        }
    });
    let mut results = results.into_inner().map_err(|_| "a case thread panicked")?;
    results.sort_by_key(|r| r.0);
    let mut lines = Vec::new();
    let mut failed = 0;
    println!("{:<44} {:>6} {:>9} {:>11}  change since last run", "case", "", "ms/tick", "work/tick");
    for (_, r) in &results {
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                println!("ERROR {e}");
                failed += 1;
                continue;
            }
        };
        let past = out::history_for(&history, &r.case.id, 10);
        let line = out::history_line(r, &commit);
        let mut shown = past.clone();
        shown.push(line.clone());
        out::write_case(&dir, r, &shown)?;
        let mut change = String::new();
        if let Some(last) = past.last() {
            if last.contains("\"pass\":true") != r.pass() {
                change.push_str(if r.pass() { "now PASS; " } else { "now WRONG; " });
            }
            if let Some(w) = out::field(last, "work").filter(|w| *w > 0.0) {
                let d = r.work / w - 1.0;
                if d.abs() > 0.02 {
                    change.push_str(&format!("work {:+.0}%; ", d * 100.0));
                }
            }
            for j in &r.judged {
                // History keeps six decimals; wall-clock series move with the machine, so only a tenth counts.
                let timed = matches!(j.expect.series.as_str(), "ms_tick" | "us_pixel");
                let tol = |v: f64| if timed { 0.1 * v.abs() } else { 1e-6f64.max(1e-4 * v.abs()) };
                if let Some(v) = out::field(last, &out::label(&j.expect))
                    && (v - j.value).abs() > tol(v)
                {
                    change.push_str(&format!("{} {} -> {}; ", out::label(&j.expect), fmt(v), fmt(j.value)));
                }
            }
        } else {
            change.push_str("first run");
        }
        println!("{:<44} {:>6} {:>9.2} {:>11.0}  {}", r.case.id, if r.pass() { "PASS" } else { "WRONG" }, r.ms_tick, r.work, change);
        for j in r.judged.iter().filter(|j| !j.pass) {
            let e = &j.expect;
            println!("    WRONG {:<6} {} = {} [{} .. {}]", e.kind, out::label(e), fmt(j.value), fmt(e.range[0]), fmt(e.range[1]));
        }
        if let Some(cols) = &print {
            print_series(r, cols);
        }
        lines.push(line);
    }
    if let Some(parent) = hist_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut text = history.join("\n");
    for l in &lines {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(l);
    }
    text.push('\n');
    std::fs::write(&hist_path, text).map_err(|e| e.to_string())?;
    write_index(&dir, &all, &results, &commit)?;
    if failed > 0 { Err(format!("{failed} cases did not run")) } else { Ok(std::process::ExitCode::SUCCESS) }
}

fn fmt(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let a = v.abs();
    if a != 0.0 && !(1e-3..1e5).contains(&a) { format!("{v:.3e}") } else { format!("{:.4}", v) }
}

fn print_series(r: &run::CaseRun, cols: &[String]) {
    let picked: Vec<&(String, &str, Vec<f64>)> = r.series.iter().filter(|s| if cols.is_empty() { s.0 != "ms_tick" } else { cols.contains(&s.0) }).collect();
    print!("t_s");
    for s in &picked {
        print!("\t{}", s.0);
    }
    println!();
    for (k, t) in r.t.iter().enumerate() {
        print!("{t:.2}");
        for s in &picked {
            print!("\t{}", fmt(s.2[k]));
        }
        println!();
    }
}

/// The index covers every defined case: ones not run now keep the verdict their last file recorded.
fn write_index(dir: &Path, all: &[case::Case], results: &[(usize, Result<run::CaseRun, String>)], commit: &str) -> Result<(), String> {
    let mut entries = Vec::new();
    for c in all {
        let now = results.iter().find_map(|(_, r)| r.as_ref().ok().filter(|r| r.case.id == c.id));
        let (pass, ms) = match now {
            Some(r) => (Some(r.pass()), r.ms_tick),
            None => match std::fs::read_to_string(dir.join(format!("{}.json", out::slug(&c.id)))) {
                Ok(j) => (Some(j.contains("\"pass\":true,\"ms_tick\"")), out::field(&j, "ms_tick").unwrap_or(f64::NAN)),
                Err(_) => (None, f64::NAN),
            },
        };
        if let Some(pass) = pass {
            entries.push(out::IndexEntry { id: c.id.clone(), category: c.category.clone(), title: c.title.clone(), pass, ms_tick: ms });
        }
    }
    out::write_index(dir, &entries, commit)
}

fn dump_at(c: &case::Case, t: f64, file: &str) -> Result<(), String> {
    if c.flats.is_some() {
        // A flats case runs on the live GPU path to t and writes its columns there: particles' tops beside the look's;
        // and the frame with its provenance beside them (`.raw`, for `FRAME=<file> flatsprobe`) where it has one.
        let mut short = c.clone();
        short.seconds = t;
        let r = case::flats::run(&short)?;
        std::fs::write(file, r.columns.unwrap_or_default()).map_err(|e| e.to_string())?;
        println!("{}: columns at {t} s to {file}", c.id);
        if let Some(raw) = r.raw {
            let at = Path::new(file).with_extension("raw");
            std::fs::write(&at, raw).map_err(|e| e.to_string())?;
            println!("{}: frame at {t} s to {}", c.id, at.display());
        }
        return Ok(());
    }
    let (table, settings) = c.data()?;
    let commands = c.commands(&table, settings.tick_hz)?;
    let ticks = (t * f64::from(settings.tick_hz)).round() as u64;
    let mut sim = jp_sim::Sim::new(table, settings, 0x5eed);
    for tick in 0..ticks {
        let cmds: Vec<_> = commands.iter().filter(|x| x.tick == tick).map(|x| x.command.clone()).collect();
        sim.advance(&cmds);
    }
    let p = &sim.world.particles;
    let s = sim.settings.pixel_size_m;
    let w = jp_harness::scenes::WALL as f32;
    let mut csv = String::from("id,material,x_px,y_px,vx_m_s,vy_m_s,speed_m_s,still_ticks,dilation,fe_xx,fe_xy,fe_yx,fe_yy\n");
    for k in 0..p.x_m.len() {
        let name = sim.table.get(jp_materials::MaterialId(p.material[k])).map_or("?", |m| m.name.as_str());
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            p.id[k],
            name,
            p.x_m[k] / s - w,
            p.y_m[k] / s - w,
            p.vx_m_s[k],
            p.vy_m_s[k],
            p.vx_m_s[k].hypot(p.vy_m_s[k]),
            p.still_ticks[k],
            p.dilation[k],
            p.fe_xx[k],
            p.fe_xy[k],
            p.fe_yx[k],
            p.fe_yy[k]
        ));
    }
    std::fs::write(file, csv).map_err(|e| e.to_string())?;
    println!("{} particles at {t} s to {file}", p.x_m.len());
    Ok(())
}
