//! `cargo run --release -p jp-harness --features gpu --example spraymeasure [material] [pressure_pa] [ticks] [drop_m]`
//! (pixel-game-4#179): the hose aimed straight down on the sandbox's floor from `drop_m` above it on the live GPU path.
//! Prints, over the second half of the run, the stream's width against distance from the nozzle (flying particles only,
//! by 10 cm bins: mean, spread (std) and extent of x), and the particles leaving the impact zone (moving up or sideways faster than
//! 0.5 m/s and not in the stream): their count a tick and their speeds,
//! against the exit speed. Also the particle count, which must equal what the nozzle has offered less what left.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("gravel");
    let step: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let ticks: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(300);
    let drop_m: f32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id(name).ok_or("no such material")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let (x0, y0) = (w as f32 * 0.5, h as f32 * 0.3);
    let [lo, hi] = live.hose_range(dt, 8);
    // The viewer's pressure (hose.js `pressure`): 24 steps even in the logarithm; the default step is 6, the top 23.
    let pressure_pa = lo * (hi / lo).powf(step / 23.0);
    let input = Input { x: x0, y: y0, pour: true, width_px: 8, material: m.0, aim_rad: 0.0, pressure_pa, ..Input::default() };
    let mut bins: Vec<Vec<f32>> = vec![vec![]; 20];
    let (mut ups, mut ej_n, mut ej_v) = (0u32, vec![], vec![]);
    let mut sample = 0;
    for t in 0..ticks {
        live.tick(dt, input)?;
        if t < ticks / 2 || t % 3 != 0 {
            continue;
        }
        let q = live.read_particles_of()?;
        sample += 1;
        let vexit = live.hose_speed(pressure_pa, m.0, dt, 8);
        let mut n_ej = 0u32;
        for (p, _) in &q {
            let (xm, ym) = (p[0] - x0 * s / s, p[1]);
            let _ = (xm, ym);
            let (v, vx) = (p[3], p[2]);
            let dist = (y0 * s - p[1]).max(0.0);
            if v < -0.6 * vexit.min(1e9) && dist < 2.0 * drop_m {
                let b = ((dist / 0.1) as usize).min(19);
                bins[b].push(p[0]);
            } else if v > 0.5 || vx.abs() > 0.5 {
                n_ej += 1;
                ej_v.push(p[2].hypot(p[3]));
            }
        }
        ej_n.push(n_ej);
        ups += q.len() as u32;
        if sample == 1 {
            let low = q.iter().map(|(p, _)| p[1]).fold(f32::MAX, f32::min);
            println!("lowest particle {low:.2} m");
            println!("exit speed {vexit:.2} m/s, nozzle y {:.2} m, {} particles at first sample", y0 * s, q.len());
        }
    }
    println!("{name} step {step} ({pressure_pa:.0} Pa)");
    println!("distance_m  n   mean_x_cm  std_cm  extent_cm");
    for (i, b) in bins.iter().enumerate() {
        if b.len() < 20 {
            continue;
        }
        let n = b.len() as f32;
        let mean = b.iter().sum::<f32>() / n;
        let std = (b.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt();
        let (lo, hi) = b.iter().fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
        println!("{:.2}  {:5}  {:7.2}  {:6.2}  {:7.2}", i as f32 * 0.1 + 0.05, b.len(), mean * 100.0, std * 100.0, (hi - lo) * 100.0);
    }
    ej_v.sort_by(f32::total_cmp);
    let pick = |f: f32| ej_v.get(((ej_v.len() as f32 - 1.0) * f) as usize).copied().unwrap_or(0.0);
    let mean_n = ej_n.iter().sum::<u32>() as f32 / ej_n.len().max(1) as f32;
    println!("ejecta: mean {mean_n:.1} particles a sample, speed median {:.2} p90 {:.2} max {:.2} m/s; mean count {:.0}", pick(0.5), pick(0.9), pick(1.0), ups as f32 / sample.max(1) as f32);
    Ok(())
}
