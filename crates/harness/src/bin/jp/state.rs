//! `jp state <file> [--run <s>] [--every <ticks>] [--csv <out.csv>] [--frame <out.png>] [--save <out>]`: loads a
//! save file (ADR 0031) and says what is in it; with `--run`, steps it on with phases timed by the wall clock and
//! prints the metrics columns every `--every` ticks (default 30), all of them per tick into `--csv`, and a summary
//! of where the time went.

use jp_harness::metrics::{self, COLUMNS};
use jp_harness::{media, run};
use jp_materials::MaterialId;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::Instant;

fn now_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3
}

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let path = a.first().ok_or("usage: jp state <file> [--run s] [--every ticks] [--csv out.csv] [--frame out.png] [--save out]")?;
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let head = jp_sim::SaveHeader::read(&bytes)?;
    let (mut sim, sc, id) = run::load_state(&bytes)?;
    println!(
        "{path}: {} at {} m, tick {} ({:.2} s), physics v{} (this build v{})",
        id.name(),
        head.pixel_size_m,
        sim.tick,
        sim.seconds(),
        head.physics,
        jp_sim::PHYSICS_VERSION
    );
    println!("hash {:016x}", sim.hash());
    describe(&sim);
    if let Some(out) = opt("--frame") {
        media::png(&PathBuf::from(out), &jp_render::render(&sim.snapshot(), &sim.table, sc.view), 2)?;
    }
    let Some(secs) = opt("--run") else { return Ok(ExitCode::SUCCESS) };
    let secs: f64 = secs.parse().map_err(|e| format!("--run: {e}"))?;
    let every: u64 = opt("--every").map(|x| x.parse().map_err(|e| format!("--every: {e}"))).transpose()?.unwrap_or(30);
    let mut csv = opt("--csv").map(|p| std::fs::File::create(&p).map_err(|e| format!("{p}: {e}"))).transpose()?;
    let phases = metrics::phase_columns();
    let header = COLUMNS.iter().map(|c| c.to_string()).chain(["tick_ms".into()]).chain(phases.iter().cloned()).collect::<Vec<_>>().join(",");
    if let Some(f) = &mut csv {
        writeln!(f, "{header}").map_err(|e| format!("{e}"))?;
    }
    let shown = ["tick", "particles", "added", "woken", "settled", "settled_px", "substeps", "pcg_iter", "grid_cells", "y_max_px"];
    println!("{}  tick_ms", shown.join("  "));
    sim.set_clock(Some(now_ms));
    let (mut total, mut worst, mut sum) = (0.0f64, 0.0f64, vec![0.0f64; phases.len()]);
    let ticks = sim.step().ticks(secs);
    for _ in 0..ticks {
        let t0 = now_ms();
        sim.advance(&run::commands_at(&sc, sim.tick));
        let ms = now_ms() - t0;
        (total, worst) = (total + ms, worst.max(ms));
        let row = metrics::row(&sim);
        for (s, m) in sum.iter_mut().zip(sim.last.phase_ms) {
            *s += m;
        }
        if let Some(f) = &mut csv {
            let cells: Vec<String> =
                row.iter().map(|x| format!("{x}")).chain([format!("{ms:.3}")]).chain(sim.last.phase_ms.iter().map(|x| format!("{x:.3}"))).collect();
            writeln!(f, "{}", cells.join(",")).map_err(|e| format!("{e}"))?;
        }
        if sim.tick.is_multiple_of(every) {
            let cell = |c: &str| COLUMNS.iter().position(|x| *x == c).map_or(0.0, |i| row[i]);
            println!("{}  {ms:.2}", shown.iter().map(|c| format!("{}", cell(c))).collect::<Vec<_>>().join("  "));
        }
    }
    let n = ticks.max(1) as f64;
    println!("{ticks} ticks: mean {:.2} ms, worst {worst:.2} ms; per tick by phase (matter's own phases follow 'matter'):", total / n);
    for (p, s) in phases.iter().zip(&sum) {
        println!("  {p:<14} {:>7.3}", s / n);
    }
    describe(&sim);
    if let Some(out) = opt("--save") {
        std::fs::write(&out, sim.save(id.index(), id.name())).map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Particles and settled pixels by material, and where the particles are.
fn describe(sim: &jp_sim::Sim) {
    let name = |m: u16| sim.table.get(MaterialId(m)).map_or("?".to_string(), |x| x.name.clone());
    let mut parts: BTreeMap<u16, u32> = BTreeMap::new();
    for &m in &sim.world.particles.material {
        *parts.entry(m).or_default() += 1;
    }
    let mut pix: BTreeMap<u16, u32> = BTreeMap::new();
    for (_, c) in sim.world.chunks() {
        for &m in c.material.iter().filter(|&&m| m != 0) {
            *pix.entry(m).or_default() += 1;
        }
    }
    let list = |m: &BTreeMap<u16, u32>| m.iter().map(|(k, v)| format!("{} {v}", name(*k))).collect::<Vec<_>>().join(", ");
    let row = metrics::row(sim);
    let cell = |c: &str| COLUMNS.iter().position(|x| *x == c).map_or(0.0, |i| row[i]);
    println!("particles {} ({}), y {:.0} to {:.0} px", sim.world.particles.len(), list(&parts), cell("y_min_px"), cell("y_max_px"));
    println!("pixels: settled {}, ground {}, loose {} ({}); bodies {}", cell("settled_px"), cell("ground_px"), cell("loose_px"), list(&pix), sim.bodies.len());
    println!("mass: particles {:.3} kg, pixels {:.3} kg, out {:.3} kg", cell("particle_kg"), cell("pixel_kg"), cell("outflow_kg"));
}
