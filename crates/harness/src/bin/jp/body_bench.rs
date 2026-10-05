//! `jp bench bodies <n> <repeats>`: brief 10's budget, 2,000 sleeping bodies beside one active screen cost within 10
//! percent of the active screen alone. The active screen is the sandbox in use at the 1.5 cm play pixel: the topple
//! scene over its first 2.5 s, while everything in it moves, with water pouring into it. The sleeping bodies are rock
//! boxes in stacks of four on a floor beyond its right wall. The topple alone, with no water, is timed too and shown:
//! it is what the sleeping bodies cost the rigid solver. Cases are timed in turn, the fastest of each kept. Exits
//! non-zero over budget.

use jp_harness::run::{self, commands_at};
use jp_harness::scenes::{SceneId, SANDBOX_W, WALL};
use jp_sim::{Command, Launch, PixelRect, Sim};
use std::process::ExitCode;

const S: f32 = 0.015;
const BUDGET: f64 = 1.10;
const SIDE: i32 = 6;
const PITCH: i32 = 8;
const STACK: i32 = 4;
const SETTLE_TICKS: u32 = 1200;
/// The topple scene's active part: by 2.5 s the first bodies come to rest.
const ACTIVE_TICKS: u64 = 150;

fn field(sim: &Sim, n: i32) -> Result<Vec<Command>, String> {
    let rock = sim.table.id("rock").ok_or("no rock in the table")?;
    let x0 = SANDBOX_W + 2 * WALL + 100;
    let cols = (n + STACK - 1) / STACK;
    let mut c = vec![Command::Fill { material: rock, rect: PixelRect { x0, y0: 0, x1: x0 + cols * PITCH + PITCH, y1: WALL } }];
    for i in 0..n {
        let (x, y) = (x0 + PITCH / 2 + (i / STACK) * PITCH, WALL + (i % STACK) * SIDE);
        c.push(Command::Body { material: rock, rect: PixelRect { x0: x, y0: y, x1: x + SIDE, y1: y + SIDE }, launch: Launch::default() });
    }
    Ok(c)
}

/// A spout over the middle of the sandbox: 40 px wide at 60 rows a second, 6,000 water pixels over the active part.
fn pour(sim: &Sim) -> Result<Command, String> {
    let water = sim.table.id("water").ok_or("no water in the table")?;
    Ok(Command::Pour { material: water, x: 150, y: WALL + 200, width: 40, rows_per_s: 60.0, duration_ticks: ACTIVE_TICKS as u32 })
}

/// The scene's ms a tick with `n` sleeping bodies beside it, and how many of them were still awake when timing began.
fn time(n: i32, water: bool) -> Result<(f64, usize), String> {
    let (mut sim, sc) = run::new_sim(SceneId::Topple, S)?;
    sim.advance(&field(&sim, n)?);
    for _ in 0..SETTLE_TICKS {
        if sim.bodies.iter().all(|(_, p)| p.sleeping) {
            break;
        }
        sim.advance(&[]);
    }
    let awake = sim.bodies.iter().filter(|(_, p)| !p.sleeping).count();
    let start = std::time::Instant::now();
    for t in 0..ACTIVE_TICKS {
        let mut c = commands_at(&sc, t);
        if water && t == 0 {
            c.push(pour(&sim)?);
        }
        sim.advance(&c);
    }
    Ok((start.elapsed().as_secs_f64() * 1000.0 / ACTIVE_TICKS as f64, awake))
}

pub(crate) fn run(a: &[String]) -> Result<ExitCode, String> {
    let get = |i: usize| a.get(i).ok_or("usage: jp bench bodies <n> <repeats>".to_string());
    let n: i32 = get(0)?.parse().map_err(|e| format!("{e}"))?;
    let repeats: u32 = get(1)?.parse().map_err(|e| format!("{e}"))?;
    let (mut alone, mut beside, mut awake) = ([f64::MAX; 2], [f64::MAX; 2], 0);
    for _ in 0..repeats.max(1) {
        for (k, water) in [false, true].into_iter().enumerate() {
            alone[k] = alone[k].min(time(0, water)?.0);
            let (ms, w) = time(n, water)?;
            beside[k] = beside[k].min(ms);
            awake = awake.max(w);
        }
    }
    let per_body_ns = |k: usize| (beside[k] - alone[k]) * 1e6 / f64::from(n.max(1));
    println!(
        "rigid only: topple {:.3} ms/tick, beside {n} sleeping {:.3} ms/tick, ratio {:.2}, {:.1} ns a sleeping body (shown)",
        alone[0],
        beside[0],
        beside[0] / alone[0],
        per_body_ns(0)
    );
    let ratio = beside[1] / alone[1];
    let verdict = if ratio <= BUDGET { "PASS" } else { "WRONG" };
    println!(
        "active screen (topple and pour): {:.3} ms/tick, beside {n} sleeping ({awake} awake at start) {:.3} ms/tick",
        alone[1], beside[1]
    );
    println!("ratio {ratio:.3}, budget {BUDGET:.2}: {verdict}");
    Ok(if ratio <= BUDGET { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
