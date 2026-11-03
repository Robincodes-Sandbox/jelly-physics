//! `jp twin <still|slosh|drop|dam|packed|all> [--seconds s] [--every ticks] [--set section.key=value ...]`
//!
//! The same water on the CPU reference (settling off, so like for like) and on the GPU solver, from one world,
//! sampled every few ticks: the surface per column, the velocity field, the energies. Each setup is judged against
//! theory where there is one (sloshing period, wave and dam-break front speeds, rest). Written to
//! `public/twin/<setup>/` as CSVs and one page; `all` also writes `public/twin/index.html`. `--set` overrides settings
//! as `jp cases --set` does, in both paths.

mod analysis;
mod dye;
mod figures;
mod page;
mod plot;
mod sample;
mod setups;
mod tracer;

use jp_harness::case::{set_key, toml_text};
use jp_harness::run;
use jp_materials::{MATERIALS_TOML, SETTINGS_TOML, Settings, Table};
use sample::Sample;
use setups::Kind;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub struct Series {
    pub samples: Vec<Sample>,
    pub adapter: String,
}

struct Options {
    seconds: f64,
    every: Option<u32>,
    sets: Vec<(String, toml::Value)>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn commit() -> String {
    let out = std::process::Command::new("git").args(["describe", "--always", "--dirty"]).current_dir(root()).output();
    out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "unknown".into())
}

/// Settings and table with the overrides applied, through the same parser as the data files.
fn data(sets: &[(String, toml::Value)]) -> Result<(Table, Settings), String> {
    let (mut settings, mut materials) = (SETTINGS_TOML.to_string(), MATERIALS_TOML.to_string());
    for (k, v) in sets {
        let (head, key) = k.split_once('.').ok_or(format!("override {k} needs section.key"))?;
        let text = toml_text(v);
        if head == "settings" {
            settings = set_key(&settings, None, key, &text).ok_or(format!("no setting {key}"))?;
        } else if settings.lines().any(|l| l.trim() == format!("[{head}]")) {
            settings = set_key(&settings, Some(&format!("[{head}]")), key, &text).ok_or(format!("no setting {k}"))?;
        } else {
            materials = set_key(&materials, Some(&format!("name = \"{head}\"")), key, &text).ok_or(format!("no material key {k}"))?;
        }
    }
    Ok((Table::parse(&materials).map_err(|e| e.0)?, Settings::parse(&settings).map_err(|e| e.0)?))
}

fn run_path(kind: Kind, o: &Options, gpu_path: bool, every: u32) -> Result<(Series, setups::Geo, f64), String> {
    let (table, settings) = data(&o.sets)?;
    let mut b = setups::build(kind, table, settings)?;
    b.sim.advance(&b.commands);
    setups::after_first_tick(kind, &mut b.sim)?;
    let hz = b.sim.settings.tick_hz;
    let g = b.sim.settings.gravity_m_s2;
    let water = b.sim.table.id("water").ok_or("no water")?.0;
    let take = |sim: &jp_sim::Sim, geo: &setups::Geo, tick: u32| sample::take(&sim.world.particles, water, geo, g, f64::from(tick) / f64::from(hz));
    let mut samples = vec![take(&b.sim, &b.geo, 0)];
    let mut gpu: Option<jp_gpu::GpuMatter> = None;
    for tick in 1..=(o.seconds * f64::from(hz)).round() as u32 {
        let read = tick % every == 0;
        if gpu_path {
            b.sim.advance_with(&[], |w, tb, st, dt| run::gpu_step(&mut gpu, w, tb, st, dt, read)).map_err(|e| format!("twin needs a GPU: {e}"))?;
        } else {
            b.sim.advance(&[]);
        }
        if read {
            samples.push(take(&b.sim, &b.geo, tick));
        }
    }
    let adapter = gpu.as_ref().map_or_else(|| "cpu".to_string(), |g| g.adapter.clone());
    Ok((Series { samples, adapter }, b.geo, f64::from(g)))
}

fn csv(dir: &Path, name: &str, s: &Series, pe0: f64) -> Result<(), String> {
    let mut a = String::from("t_s,ke_j,pe_j,total_j,vmax_m_s,v99_m_s,density_px,compression,level_px,particles\n");
    let mut b = String::new();
    for x in &s.samples {
        let pe = x.pe_j - pe0;
        let _ = writeln!(
            a,
            "{:.4},{:.6e},{:.6e},{:.6e},{:.5},{:.5},{:.4},{:.5},{:.3},{}",
            x.t_s,
            x.ke_j,
            pe,
            x.ke_j + pe,
            x.vmax_m_s,
            x.v99_m_s,
            x.density_px,
            x.compression,
            x.level_px,
            x.n
        );
        let _ = write!(b, "{:.4}", x.t_s);
        for v in &x.h_top {
            let _ = write!(b, ",{v:.2}");
        }
        b.push('\n');
    }
    std::fs::write(dir.join(format!("{name}.csv")), a).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("surface_{name}.csv")), b).map_err(|e| e.to_string())
}

#[allow(clippy::type_complexity, reason = "the rows and the surface series, unpacked at the one caller")]
fn one(kind: Kind, o: &Options, commit: &str) -> Result<(Vec<analysis::Row>, Vec<(f64, f64)>), String> {
    let hz = data(&o.sets)?.1.tick_hz;
    let every = o.every.unwrap_or_else(|| ((kind.default_every_s() * f64::from(hz)).round() as u32).max(1));
    let (c, g) = std::thread::scope(|sc| {
        let c = sc.spawn(|| run_path(kind, o, false, every));
        let g = sc.spawn(|| run_path(kind, o, true, every));
        (c.join().map_err(|_| "cpu thread panicked".to_string()).and_then(|r| r), g.join().map_err(|_| "gpu thread panicked".to_string()).and_then(|r| r))
    });
    let ((cpu, geo, grav), (gpu, _, _)) = (c?, g?);
    let mut a = analysis::analyse(kind, &geo, &cpu, &gpu, grav);
    let tr = tracer::compute(&cpu, &gpu, &geo);
    let (mut note, mut med) = (String::new(), Vec::new());
    match &tr {
        Ok(t) => {
            a.rows.extend(tracer::rows(kind, t));
            a.charts.extend(tracer::charts(t));
            med = tracer::median_series(t);
        }
        Err(e) => note = e.clone(),
    }
    let dir = root().join("public/twin").join(kind.name());
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let pe0 = cpu.samples[0].pe_j;
    csv(&dir, "cpu", &cpu, pe0)?;
    csv(&dir, "gpu", &gpu, gpu.samples[0].pe_j)?;
    if let Ok(t) = &tr {
        std::fs::write(dir.join("tracer.csv"), tracer::csv(t)).map_err(|e| e.to_string())?;
    }
    let dyed = dye::write(&dir, &geo, &cpu, &gpu, tr.is_ok())?;
    let sets = if o.sets.is_empty() { "none".to_string() } else { o.sets.iter().map(|(k, v)| format!("{k}={}", toml_text(v))).collect::<Vec<_>>().join(", ") };
    page::write(
        &dir,
        kind,
        &geo,
        &cpu,
        &gpu,
        &a,
        &page::Meta { commit, adapter: &gpu.adapter, sets: &sets, seconds: o.seconds, every, note: &note, dye: &dyed },
    )?;
    page::print_table(kind.name(), &a.rows);
    Ok((a.rows, med))
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let mut o = Options { seconds: 10.0, every: None, sets: Vec::new() };
    let mut which = None;
    let mut i = 0;
    while i < args.len() {
        let next = |i: usize| args.get(i + 1).ok_or(format!("{} needs a value", args[i]));
        match args[i].as_str() {
            "--seconds" => o.seconds = next(i)?.parse().map_err(|e| format!("--seconds: {e}"))?,
            "--every" => o.every = Some(next(i)?.parse().map_err(|e| format!("--every: {e}"))?),
            "--set" => {
                let (k, v) = next(i)?.split_once('=').ok_or("--set key=value")?;
                let value = toml::from_str::<toml::Table>(&format!("v = {v}"))
                    .ok()
                    .and_then(|t| t.get("v").cloned())
                    .unwrap_or_else(|| toml::Value::String(v.to_string()));
                o.sets.push((k.to_string(), value));
            }
            w => which = Some(w.to_string()),
        }
        i += if args[i].starts_with("--") { 2 } else { 1 };
    }
    let which = which.ok_or("usage: jp twin <still|slosh|drop|dam|packed|all> [--seconds s] [--every ticks] [--set k=v ...]")?;
    let kinds: Vec<Kind> = if which == "all" { setups::ALL.to_vec() } else { vec![Kind::parse(&which).ok_or(format!("no setup {which}"))?] };
    let commit = commit();
    let mut done = Vec::new();
    for k in kinds {
        let (rows, med) = one(k, &o, &commit)?;
        done.push((k, rows, med));
    }
    if which == "all" {
        page::write_index(&root().join("public/twin"), &done)?;
    }
    Ok(ExitCode::SUCCESS)
}
