//! `cargo run --release -p jp-harness --features gpu --example splash [pixel_m] [seconds]`: tools/splash-check.mjs's
//! block (40 x 60 px of water at rest, 60 px above the floor, 20 px from the left wall of the sandbox) on the live GPU
//! path headless, at the pixel size given (0.015 is x1, 0.0375 the game's x2.5, 0.15 x10), pixel-game-4#324. Every 6
//! ticks: the left wall's run-up and the splash top (5th highest particle, px above the floor), mean height, mean
//! |v|^2, energy a kg over the block's at rest, substeps. Then one summary line. `FLIP_RELAX_S`, `MAX_SUBSTEP_S` and
//! `TICK_HZ` in the environment override the settings, for the experiment only.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

const WALL: f32 = 4.0;
const RANK: usize = 5;

fn env_f(k: &str) -> Option<f32> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let px: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.015);
    let k = px / 0.015;
    let secs: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(7.0 * k.sqrt());
    let (mut sim, sc) = new_sim(SceneId::Sandbox, px)?;
    if let Some(v) = env_f("FLIP_RELAX_S") { sim.settings.matter.flip_relax_s = v; }
    if let Some(v) = env_f("MAX_SUBSTEP_S") { sim.settings.matter.max_substep_s = v; }
    if let Some(v) = env_f("TICK_HZ") { sim.settings.tick_hz = v as u32; }
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let water = sim.table.id("water").map(|m| m.0).ok_or("no water")?;
    live.place(24, 64, 64, 124, water);
    let g = 9.81f32;
    let e0 = g * 90.0 * px;
    let (mut wall_pk, mut top_pk, mut e_pk, mut sub_max, mut sub_sum, mut n_ticks) = (0f32, 0f32, 0f32, 0u32, 0u64, 0u64);
    let ticks = (secs * hz as f32) as u32;
    for t in 1..=ticks {
        live.tick(dt, Input { pour: false, ..Input::default() })?;
        sub_max = sub_max.max(live.substeps);
        sub_sum += u64::from(live.substeps);
        n_ticks += 1;
        if t % (6 * (hz / 60).max(1)) != 0 {
            continue;
        }
        let p = live.read_particles()?;
        if p.is_empty() {
            continue;
        }
        let mut wall: Vec<f32> = p.iter().filter(|q| q[0] / px < WALL + 3.0).map(|q| q[1] / px - WALL).collect();
        let mut top: Vec<f32> = p.iter().map(|q| q[1] / px - WALL).collect();
        let rank = |v: &mut Vec<f32>| { v.sort_by(|a, b| b.total_cmp(a)); v.get(RANK - 1).or(v.last()).copied().unwrap_or(0.0) };
        let (wr, tr) = (rank(&mut wall), rank(&mut top));
        let n = p.len() as f32;
        let hy = p.iter().map(|q| q[1] / px - WALL).sum::<f32>() / n;
        let v2 = p.iter().map(|q| q[2] * q[2] + q[3] * q[3]).sum::<f32>() / n;
        let e = (0.5 * v2 + g * hy * px) / e0;
        wall_pk = wall_pk.max(wr);
        top_pk = top_pk.max(tr);
        e_pk = e_pk.max(e);
        println!("t {:6.2} np {:5} sub {} wall {:6.1} top {:6.1} hy {:6.1} v2 {:7.3} e {:5.3}", t as f32 * dt, p.len(), live.substeps, wr, tr, hy, v2, e);
    }
    println!(
        "SUMMARY px {px} k {k} flip_relax_s {} max_substep_s {} tick_hz {hz} wall_peak {wall_pk:.1} top_peak {top_pk:.1} e_peak {e_pk:.3} substeps mean {:.2} max {sub_max}",
        sim.settings.matter.flip_relax_s,
        sim.settings.matter.max_substep_s,
        sub_sum as f64 / n_ticks.max(1) as f64
    );
    Ok(())
}
