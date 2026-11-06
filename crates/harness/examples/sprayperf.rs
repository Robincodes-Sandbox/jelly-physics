//! Tick cost of the granular hose closure (#179): `sprayperf scene [ticks]`, scene `spray` (gravel hose, normal
//! pressure, measured while pouring), `high` (the same at high pressure), `heap` (the same hose for 5 s, then 5 s at rest, measured with no jet) or `water`
//! (a water hose, measured while pouring). Same sandbox, canvas and nozzle as `spraymeasure`. Prints the waited tick
//! (CPU wall time to the GPU finishing, median and spread), substeps, and one substep and the heat pass timed on the
//! GPU by phase and kernel (medians of five timings). Uses only the API master has, so it builds there unchanged.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};

const CANVAS: (u32, u32) = (1225, 672);
const WIDTH: u32 = 8;
const DROP_M: f32 = 3.0;
const POUR_TICKS: u32 = 300;
const REST_TICKS: u32 = 300;
const PROFILES: usize = 5;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let scene = a.get(1).map(String::as_str).unwrap_or("spray");
    let measure: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(120);
    // Pressure steps of 23 on the hose slider, as spraymeasure's normal and high rows.
    let (material, rest, step) = match scene {
        "spray" => ("gravel", 0, 6.0),
        "high" => ("gravel", 0, 23.0),
        "heap" => ("gravel", REST_TICKS, 6.0),
        "water" => ("water", 0, 6.0),
        _ => return Err("scene spray | high | heap | water".into()),
    };
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id(material).ok_or("no such material")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, sc.view);
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&look);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let nozzle = [0.5 * look.w as f32 * s, WALL as f32 * s + DROP_M];
    let scale = (CANVAS.0 as f32 / look.w as f32).min(CANVAS.1 as f32 / look.h as f32);
    let off = [0.5 * (CANVAS.0 as f32 - look.w as f32 * scale), 0.5 * (CANVAS.1 as f32 - look.h as f32 * scale)];
    let [lo, hi] = live.hose_range(dt, WIDTH);
    let pressure_pa = lo * (hi / lo).powf(step / 23.0);
    let hose = Input {
        x: off[0] + (nozzle[0] / s - look.x0 as f32) * scale,
        y: off[1] + (look.h as f32 + look.y0 as f32 - nozzle[1] / s) * scale,
        pour: true,
        width_px: WIDTH,
        material: m.0,
        pressure_pa,
        ..Input::default()
    };
    let idle = Input { pour: false, ..hose };
    let (mut ms, mut subs) = (Vec::new(), Vec::new());
    let total = POUR_TICKS + rest + measure;
    for t in 0..total {
        let input = if t < POUR_TICKS || rest == 0 { hose } else { idle };
        let start = std::time::Instant::now();
        live.tick(dt, input)?;
        live.wait()?;
        if t >= POUR_TICKS + rest {
            ms.push(start.elapsed().as_secs_f64() * 1000.0);
            subs.push(f64::from(live.substeps));
        }
        if live.substeps >= sim.settings.matter.max_substeps || !live.vmax.is_finite() {
            return Err(format!("guard at tick{t}: vmax{}, substeps{}", live.vmax, live.substeps));
        }
    }
    let np = live.read_particles_of()?.len();
    let mut sorted = ms.clone();
    sorted.sort_by(f64::total_cmp);
    let pick = |f: f64| sorted[((sorted.len() - 1) as f64 * f) as usize];
    println!(
        "{scene}: {material}, {pressure_pa:.1}Pa, {np} particles, substeps median{}, waited tick median{:.3} p10{:.3} p90{:.3}ms over{measure}",
        median(&mut subs),
        pick(0.5),
        pick(0.1),
        pick(0.9)
    );
    let mut runs: Vec<Vec<(String, f64, usize)>> = Vec::new();
    for _ in 0..PROFILES {
        let mut p = live.matter.profile()?;
        p.extend(live.matter.profile_heat()?.into_iter().map(|(n, ms, k)| (format!("heat:{n}"), ms, k)));
        runs.push(p);
    }
    for (name, _, k) in &runs[0] {
        let mut v: Vec<f64> = runs.iter().filter_map(|r| r.iter().find(|e| &e.0 == name).map(|e| e.1)).collect();
        println!("  {name:<28} {:>8.4}ms  x{k}", median(&mut v));
    }
    Ok(())
}
