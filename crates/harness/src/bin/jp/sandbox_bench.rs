//! `jp bench sandbox <material,...> <seconds>`: the sandbox at the 1.5 cm play pixel with a 40 px pour of each
//! material, side by side, timed a second at a time with the matter step's substeps, projection iterations and grid.
//! What the viewer's sandbox costs when Robin pours things in.

use jp_harness::run::{self, commands_at};
use jp_harness::scenes::{SceneId, WALL};
use jp_sim::Command;
use std::process::ExitCode;

const S: f32 = 0.015;
const WIDTH: i32 = 40;

pub(crate) fn run(a: &[String]) -> Result<ExitCode, String> {
    let usage = || "usage: jp bench sandbox <material,...> <seconds>".to_string();
    let names: Vec<&str> = a.first().ok_or_else(usage)?.split(',').collect();
    let seconds: u64 = a.get(1).ok_or_else(usage)?.parse().map_err(|e| format!("{e}"))?;
    let (mut sim, sc) = run::new_sim(SceneId::Sandbox, S)?;
    let hz = u64::from(sim.settings.tick_hz);
    let mut c = commands_at(&sc, 0);
    for (i, name) in names.iter().enumerate() {
        let material = sim.table.id(name).ok_or(format!("no {name} in the table"))?;
        let x = 40 + i as i32 * (WIDTH + 30);
        c.push(Command::Pour { material, x, y: WALL + 200, width: WIDTH, rows_per_s: 30.0, duration_ticks: (seconds * hz) as u32 });
    }
    sim.advance(&c);
    println!("s  particles  ms/tick  substeps(max)  pcg(max)  grid cells  guard");
    for s in 0..seconds {
        let (mut ms, mut sub, mut pcg, mut guard) = (0.0f64, 0u32, 0u32, false);
        for _ in 0..hz {
            let t = std::time::Instant::now();
            let st = sim.advance(&[]);
            ms += t.elapsed().as_secs_f64() * 1000.0;
            sub = sub.max(st.matter.substeps);
            pcg = pcg.max(st.matter.pcg_iterations_max);
            guard |= st.matter.hit_substep_guard;
        }
        let last = sim.last.matter;
        println!(
            "{:<2} {:>9}  {:>7.2}  {:>13}  {:>8}  {:>10}  {}",
            s + 1,
            sim.world.particles.len(),
            ms / hz as f64,
            sub,
            pcg,
            last.grid_cells,
            guard
        );
    }
    Ok(ExitCode::SUCCESS)
}
