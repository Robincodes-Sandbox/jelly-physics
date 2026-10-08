//! `cargo run --release -p jp-harness --features gpu --example hosetrace [pressure_pa] [aim_deg] [ticks]`: the hose
//! (ADR 0051) into the empty sandbox at 1.5 cm on the live GPU path, tick by tick: the count, the nozzle's height, the
//! highest and lowest particle and the mean and fastest upward speed, to see where a jet goes in its first moments.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let pressure_pa: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(2000.0);
    let aim_rad = a.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(180.0).to_radians();
    let ticks: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(20);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id("water").ok_or("no water")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let input = Input { x: w as f32 * 0.5, y: h as f32 * 0.3, pour: true, width_px: 16, material: m.0, aim_rad, pressure_pa, ..Input::default() };
    for t in 0..ticks {
        live.tick(dt, input)?;
        let q = live.read_particles_of()?;
        let n = q.len().max(1) as f32;
        let (mut top, mut low, mut vy, mut vyx, mut ym) = (f32::MIN, f32::MAX, 0f32, f32::MIN, 0f32);
        for (p, _) in &q {
            top = top.max(p[1] / s);
            low = low.min(p[1] / s);
            ym += p[1] / s / n;
            vy += p[3] / n;
            vyx = vyx.max(p[3]);
        }
        println!("tick {t:3} n {:5} sub {} mean_y {ym:6.1} top {top:6.1} low {low:6.1} px  mean vy {vy:6.2}  max vy {vyx:6.2} m/s", q.len(), live.substeps);
    }
    Ok(())
}
