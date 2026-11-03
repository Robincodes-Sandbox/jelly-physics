//! `jp compare [filter ...] [--cpu-only] [--no-bands]`: the like-for-like measure of ADR 0032, step 5. A fixed set of
//! workloads, each run on every path that takes it with the same metrics:
//! - `cpu`: the reference as shipped, settling on;
//! - `cpu-awake`: the reference with settling off, the same work the GPU does today;
//! - `gpu`: the GPU solver, which reads back one float a tick (the CFL speed), so a tick's time includes the GPU's.
//!
//! Then the dam break's bands on both paths, side by side. Every row is appended to `tests/history/compare.jsonl`
//! with the commit, so each port step is read against the baseline. Tick 0 builds the solver and is reported apart.
//!
//! Each run first reads how busy the machine is (load average, GPU utilisation). A run on a busy machine is printed
//! as such and recorded with `"quiet":false`; only quiet rows are a baseline.

use jp_harness::run::{self, RunConfig};
use jp_harness::scenes::{self, SceneId};
use jp_harness::{bands::Verdict, measures};
use jp_sim::Sim;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

#[derive(Clone, Copy)]
enum Kind {
    /// The dam break at 0.1 m with every length times `k`; `still` fills the tank to 0.8 of its height at rest.
    Dam {
        k: f32,
        still: bool,
    },
    Scene {
        id: SceneId,
        pixel_m: f32,
    },
}

struct Load {
    name: &'static str,
    kind: Kind,
    ticks: u64,
}

const LOADS: &[Load] = &[
    Load { name: "dam-9k", kind: Kind::Dam { k: 1.0, still: false }, ticks: 300 },
    Load { name: "dam-50k", kind: Kind::Dam { k: 2.33, still: false }, ticks: 240 },
    Load { name: "dam-94k", kind: Kind::Dam { k: 3.2, still: false }, ticks: 180 },
    Load { name: "dam-230k", kind: Kind::Dam { k: 5.0, still: false }, ticks: 120 },
    Load { name: "tank-94k-still", kind: Kind::Dam { k: 1.43, still: true }, ticks: 180 },
    Load { name: "strata-0.05", kind: Kind::Scene { id: SceneId::Strata, pixel_m: 0.05 }, ticks: 420 },
    Load { name: "sand-pour-0.05", kind: Kind::Scene { id: SceneId::SandPour, pixel_m: 0.05 }, ticks: 300 },
];

#[derive(Clone, Copy, PartialEq)]
enum Route {
    Cpu,
    CpuAwake,
    Gpu,
}

impl Route {
    fn name(self) -> &'static str {
        match self {
            Route::Cpu => "cpu",
            Route::CpuAwake => "cpu-awake",
            Route::Gpu => "gpu",
        }
    }
}

struct Row {
    device: String,
    particles_start: usize,
    awake_mean: f64,
    matter_end: usize,
    first_ms: f64,
    ms: Vec<f64>,
    substeps: u64,
    /// Sum over ticks of awake particles times substeps.
    work: f64,
    holes: f32,
    spread: f32,
    energy_j_kg: f64,
    hash: u64,
}

fn build(kind: Kind) -> Result<(Sim, scenes::Scene), String> {
    match kind {
        Kind::Dam { k, still } => {
            let sz = |x: i32| (x as f32 * k).round() as i32;
            let d = scenes::DAM;
            let mut g = scenes::DamGeometry { column_w: sz(d.column_w), column_h: sz(d.column_h), tank_w: sz(d.tank_w), tank_h: sz(d.tank_h) };
            if still {
                (g.column_w, g.column_h) = (g.tank_w, g.tank_h * 4 / 5);
            }
            let (sim, _) = run::new_sim(SceneId::DamBreak, 0.1)?;
            let sc = scenes::dam(&sim.table, g);
            Ok((sim, sc))
        }
        Kind::Scene { id, pixel_m } => run::new_sim(id, pixel_m),
    }
}

fn run_one(load: &Load, path: Route, cpu_name: &str) -> Result<Row, String> {
    let (mut sim, sc) = build(load.kind)?;
    if path == Route::CpuAwake {
        sim.settings.settle.enabled = false;
    }
    let mut gpu: Option<jp_gpu::GpuMatter> = None;
    let (mut ms, mut substeps, mut work, mut first_ms, mut awake, mut particles_start) = (Vec::new(), 0u64, 0.0f64, 0.0, 0u64, 0usize);
    for t in 0..load.ticks {
        let cmds = run::commands_at(&sc, t);
        let t0 = Instant::now();
        let st = match path {
            Route::Gpu => sim.advance_with(&cmds, |w, tb, s, dt| run::gpu_step(&mut gpu, w, tb, s, dt, false))?,
            _ => sim.advance(&cmds),
        };
        let e = t0.elapsed().as_secs_f64() * 1000.0;
        let n = sim.world.particles.len();
        if t == 0 {
            (first_ms, particles_start) = (e, n);
        } else {
            ms.push(e);
            substeps += u64::from(st.matter.substeps);
            work += n as f64 * f64::from(st.matter.substeps);
            awake += n as u64;
        }
    }
    let device = match &gpu {
        Some(g) => {
            g.read_particles(&mut sim.world.particles)?;
            g.adapter.clone()
        }
        None => cpu_name.to_string(),
    };
    let snap = sim.snapshot();
    let pts = run::loose(&sim, &snap);
    let sp = measures::holes(&pts.px, &pts.py, 2.0);
    let g = f64::from(sim.settings.gravity_m_s2);
    let s = f64::from(sim.settings.pixel_size_m);
    let n = pts.px.len().max(1) as f64;
    let energy_j_kg = (0..pts.px.len()).map(|k| 0.5 * f64::from(pts.vx_m_s[k].powi(2) + pts.vy_m_s[k].powi(2)) + g * f64::from(pts.py[k]) * s).sum::<f64>() / n;
    Ok(Row {
        device,
        particles_start,
        awake_mean: awake as f64 / ms.len().max(1) as f64,
        matter_end: pts.px.len(),
        first_ms,
        ms,
        substeps,
        work,
        holes: sp.holes,
        spread: sp.spread,
        energy_j_kg,
        hash: sim.hash(),
    })
}

fn pct(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

struct Stats {
    mean: f64,
    p50: f64,
    p95: f64,
    max: f64,
    sub_tick: f64,
    ms_sub: f64,
    ns_ps: f64,
}

fn stats(r: &Row) -> Stats {
    let mut v = r.ms.clone();
    v.sort_by(f64::total_cmp);
    let total: f64 = v.iter().sum();
    let n = v.len().max(1) as f64;
    Stats {
        mean: total / n,
        p50: pct(&v, 0.5),
        p95: pct(&v, 0.95),
        max: v.last().copied().unwrap_or(0.0),
        sub_tick: r.substeps as f64 / n,
        ms_sub: total / r.substeps.max(1) as f64,
        ns_ps: total * 1e6 / r.work.max(1.0),
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn commit() -> String {
    let out = std::process::Command::new("git").args(["describe", "--always", "--dirty"]).current_dir(root()).output();
    out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "unknown".into())
}

/// GPU busy above this, or a one-minute load above this many threads, is not a quiet machine.
pub(crate) const BUSY_GPU_PCT: u32 = 15;
pub(crate) const BUSY_LOAD: f64 = 2.0;

/// (one-minute load average, GPU device utilisation in percent) before a run; macOS only, None elsewhere.
pub(crate) fn busy() -> (Option<f64>, Option<u32>) {
    let out = |cmd: &str, args: &[&str]| std::process::Command::new(cmd).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    let load = out("sysctl", &["-n", "vm.loadavg"]).and_then(|t| t.split_whitespace().nth(1).and_then(|v| v.parse().ok()));
    let gpu = out("ioreg", &["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"]).and_then(|t| {
        let key = "\"Device Utilization %\"=";
        let at = t.find(key)? + key.len();
        t[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
    });
    (load, gpu)
}

fn cpu_name() -> String {
    let brand = std::process::Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output();
    let brand = brand.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let threads =
        std::env::var("RAYON_NUM_THREADS").ok().or_else(|| std::thread::available_parallelism().ok().map(|n| n.to_string())).unwrap_or_else(|| "?".into());
    format!("{brand} ({threads} threads)")
}

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let cpu_only = a.iter().any(|x| x == "--cpu-only");
    let bands = !a.iter().any(|x| x == "--no-bands");
    let filters: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    let paths: &[Route] = if cpu_only { &[Route::Cpu, Route::CpuAwake] } else { &[Route::Cpu, Route::CpuAwake, Route::Gpu] };
    let (commit, cpu) = (commit(), cpu_name());
    let mut lines = String::new();
    println!("commit {commit}, {cpu}");
    println!(
        "{:16} {:9} {:>8} {:>8} {:>8} {:>7} {:>7} {:>7} {:>7} {:>6} {:>7} {:>8} {:>7} {:>6} {:>6} {:>8}  hash",
        "workload", "path", "start", "awake", "end", "ms/tick", "p50", "p95", "max", "sub", "ms/sub", "ns/p.sub", "first", "holes", "spread", "E J/kg"
    );
    for load in LOADS.iter().filter(|l| filters.is_empty() || filters.iter().any(|f| l.name.contains(f.as_str()))) {
        let mut means: Vec<(Route, f64)> = vec![];
        for &route in paths {
            let (load1, gpu_pct) = busy();
            let quiet = gpu_pct.is_none_or(|g| g < BUSY_GPU_PCT) && load1.is_none_or(|l| l < BUSY_LOAD);
            if !quiet {
                println!(
                    "{:16} {:9} busy machine before the run: load {:.2}, GPU {}%; not a baseline",
                    load.name,
                    route.name(),
                    load1.unwrap_or(f64::NAN),
                    gpu_pct.map_or("?".into(), |g| g.to_string())
                );
            }
            let busy_json = format!(r#""quiet":{quiet},"load1":{:.2},"gpu_busy_pct":{}"#, load1.unwrap_or(-1.0), gpu_pct.map_or(-1, i64::from));
            match run_one(load, route, &cpu) {
                Ok(r) => {
                    let s = stats(&r);
                    println!(
                        "{:16} {:9} {:>8} {:>8.0} {:>8} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>6.2} {:>7.3} {:>8.1} {:>7.0} {:>6.4} {:>6.3} {:>8.3}  {:016x}",
                        load.name,
                        route.name(),
                        r.particles_start,
                        r.awake_mean,
                        r.matter_end,
                        s.mean,
                        s.p50,
                        s.p95,
                        s.max,
                        s.sub_tick,
                        s.ms_sub,
                        s.ns_ps,
                        r.first_ms,
                        r.holes,
                        r.spread,
                        r.energy_j_kg,
                        r.hash
                    );
                    means.push((route, s.mean));
                    let _ = writeln!(
                        lines,
                        r#"{{"commit":"{commit}",{busy_json},"workload":"{}","path":"{}","device":"{}","ticks":{},"particles_start":{},"awake_mean":{:.0},"matter_end":{},"ms_tick":{:.4},"p50":{:.4},"p95":{:.4},"max":{:.4},"substeps_tick":{:.3},"ms_substep":{:.4},"ns_particle_substep":{:.2},"first_ms":{:.1},"holes":{:.5},"spread":{:.4},"energy_j_kg":{:.4},"hash":"{:016x}"}}"#,
                        load.name,
                        route.name(),
                        r.device,
                        load.ticks,
                        r.particles_start,
                        r.awake_mean,
                        r.matter_end,
                        s.mean,
                        s.p50,
                        s.p95,
                        s.max,
                        s.sub_tick,
                        s.ms_sub,
                        s.ns_ps,
                        r.first_ms,
                        r.holes,
                        r.spread,
                        r.energy_j_kg,
                        r.hash
                    );
                }
                Err(e) => {
                    println!("{:16} {:9} unsupported: {e}", load.name, route.name());
                    let _ = writeln!(
                        lines,
                        r#"{{"commit":"{commit}",{busy_json},"workload":"{}","path":"{}","unsupported":"{}"}}"#,
                        load.name,
                        route.name(),
                        e.replace('"', "'")
                    );
                }
            }
        }
        let of = |p: Route| means.iter().find(|m| m.0 == p).map(|m| m.1);
        if let (Some(g), Some(c), Some(w)) = (of(Route::Gpu), of(Route::Cpu), of(Route::CpuAwake)) {
            println!("{:16} gpu is {:.1}x cpu, {:.1}x cpu-awake", "", c / g.max(1e-9), w / g.max(1e-9));
        }
    }
    if bands && !cpu_only {
        compare_bands(&commit, &mut lines)?;
    }
    let hist = root().join("tests/history/compare.jsonl");
    let mut text = std::fs::read_to_string(&hist).unwrap_or_default();
    text.push_str(&lines);
    std::fs::write(&hist, text).map_err(|e| format!("{}: {e}", hist.display()))?;
    Ok(ExitCode::SUCCESS)
}

/// The dam break at 0.1 m judged on both paths, band by band.
fn compare_bands(commit: &str, lines: &mut String) -> Result<(), String> {
    let cpu = run::run(&RunConfig { scene: SceneId::DamBreak, pixel_size_m: 0.1, film_every: 0, until_s: None, gpu: false })?;
    let gpu = run::run(&RunConfig { scene: SceneId::DamBreak, pixel_size_m: 0.1, film_every: 0, until_s: None, gpu: true })?;
    println!("\ndam break 0.1 m bands: cpu against gpu");
    let mut wrong = [0, 0];
    for b in &cpu.bands {
        let g = gpu.bands.iter().find(|x| x.name == b.name);
        let (gl, gv) = g.map_or(("-", f64::NAN), |g| (g.verdict.label(), g.value));
        wrong[0] += usize::from(b.verdict == Verdict::Wrong);
        wrong[1] += usize::from(g.is_some_and(|g| g.verdict == Verdict::Wrong));
        println!("  {:40} {:9} {:>10.4}   {:9} {:>10.4}  {} [{} .. {}]", b.name, b.verdict.label(), b.value, gl, gv, b.unit, b.lo, b.hi);
    }
    println!("  WRONG: cpu {}, gpu {}", wrong[0], wrong[1]);
    let _ =
        writeln!(lines, r#"{{"commit":"{commit}","workload":"dam-bands-0.1","cpu_wrong":{},"gpu_wrong":{},"bands":{}}}"#, wrong[0], wrong[1], cpu.bands.len());
    Ok(())
}
