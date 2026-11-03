//! `cargo run --release -p jp-harness --features gpu --example livepour [pour_s] [rest_s]`: the viewer's heavy pour
//! (three 64 px nozzles in turn, a second each) replayed headless on the live GPU path, measured each second: count,
//! substeps, speeds, the 95th percentile height, particles per occupied pixel and the top of each 50 px band. At one
//! substep a tick the water packed to 1.9 a pixel once the pour stopped (ADR 0032, `max_substep_s`).
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let pour_s: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(60);
    let rest_s: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(20);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let s = sim.settings.pixel_size_m;
    for t in 1..=(pour_s + rest_s) * hz {
        let sec = t / hz;
        let k = (t - 1) / hz;
        let x = w as f32 * (0.25 + 0.25 * (k % 3) as f32) + ((t / 6) % 2) as f32 * 4.0;
        let input = Input { x, y: h as f32 * 0.15, pour: sec < pour_s, push: false, width_px: 64, rows: None, material: 0, ..Input::default() };
        live.tick(dt, input)?;
        if t % hz == 0 {
            let p = live.read_particles()?;
            if p.is_empty() {
                continue;
            }
            let mut sp: Vec<f32> = p.iter().map(|q| q[2].hypot(q[3])).collect();
            sp.sort_by(f32::total_cmp);
            let mut y: Vec<f32> = p.iter().map(|q| q[1] / s).collect();
            y.sort_by(f32::total_cmp);
            // Particles per occupied pixel, and the top of each 50 px band.
            let mut occ = std::collections::HashMap::new();
            let mut top = [0f32; 9];
            for q in &p {
                *occ.entry(((q[0] / s) as i32, (q[1] / s) as i32)).or_insert(0u32) += 1;
                let b = ((q[0] / s) as usize / 50).min(8);
                top[b] = top[b].max(q[1] / s);
            }
            let tops: Vec<String> = top.iter().map(|v| format!("{v:.0}")).collect();
            println!(
                "{:3} s {} np {:6} sub {} vmax {:5.2} v99 {:5.2} v50 {:5.2} p95 {:5.1} ppx {:4.2} tops {}",
                sec,
                if sec <= pour_s { "pour" } else { "rest" },
                p.len(),
                live.substeps,
                sp[sp.len() - 1],
                sp[sp.len() * 99 / 100],
                sp[sp.len() / 2],
                y[y.len() * 95 / 100],
                p.len() as f32 / occ.len() as f32,
                tops.join(" ")
            );
        }
    }
    Ok(())
}
