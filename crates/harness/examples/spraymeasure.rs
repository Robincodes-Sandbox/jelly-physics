//! Live hose measurement for #179: `spraymeasure material step ticks drop_m [out_dir]`.
//! Positions are SI after the actual viewport transform. Samples <=10 Hz; guards remain checked every tick.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, WALL};
use std::fmt::Write as _;
use std::path::PathBuf;

/// Same canvas/nozzle as the review run; bins in SI, ejection means crossing away from the incident column.
const CANVAS: (u32, u32) = (1225, 672);
const WIDTH: u32 = 8;
const BIN_M: f32 = 0.1;
const EJECT_MIN_M_S: f32 = 0.5;
const SAMPLE_HZ: u32 = 10;
const SPEED_GUARD_M_S: f32 = 50.0;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("gravel");
    let step: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let ticks: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(300);
    let drop_m: f32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let out = PathBuf::from(a.get(5).map(String::as_str).unwrap_or("target/spray/measure"));
    if !(0.0..=23.0).contains(&step) || ticks == 0 || ticks > 1200 || !(0.3..=3.0).contains(&drop_m) {
        return Err("step0..23, ticks1..1200, drop0.3..3m".into());
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id(name).ok_or("no such material")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let look = jp_harness::look::gpu_look(&sim, sc.view);
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&look);
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let floor_m = WALL as f32 * s;
    let nozzle = [0.5 * look.w as f32 * s, floor_m + drop_m];
    let scale = (CANVAS.0 as f32 / look.w as f32).min(CANVAS.1 as f32 / look.h as f32);
    let off = [0.5 * (CANVAS.0 as f32 - look.w as f32 * scale), 0.5 * (CANVAS.1 as f32 - look.h as f32 * scale)];
    let [lo, hi] = live.hose_range(dt, WIDTH);
    let pressure_pa = lo * (hi / lo).powf(step / 23.0);
    let exit = live.hose_speed(pressure_pa, m.0, dt, WIDTH);
    let input = Input {
        x: off[0] + (nozzle[0] / s - look.x0 as f32) * scale,
        y: off[1] + (look.h as f32 + look.y0 as f32 - nozzle[1] / s) * scale,
        pour: true,
        width_px: WIDTH,
        material: m.0,
        pressure_pa,
        ..Input::default()
    };
    let mut bins: Vec<Vec<f32>> = vec![vec![]; (drop_m / BIN_M).ceil() as usize];
    let (mut ej_n, mut ej_v) = (vec![], vec![]);
    let mut csv = String::from(
        "tick,particles,ejecta,max_speed_m_s,substeps,waited_ms,collisions,ejected,fallback,dust_units,deposited_units,out_units,injected_units,refused\n",
    );
    let mut sampled_ms = Vec::new();
    let period = sim.settings.tick_hz.div_ceil(SAMPLE_HZ);
    let (mut dust_out, mut dust_injected) = (0u64, 0u64);
    for t in 0..ticks {
        let start = std::time::Instant::now();
        live.tick(dt, input)?;
        live.wait()?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let air = live.matter.air()?;
        dust_out += air.dust_out_units;
        dust_injected += air.dust_injected_units;
        if air.dust_units + air.dust_deposited_units + dust_out != dust_injected || air.non_finite > 0 {
            return Err(format!("dust ledger/nonfinite guard at tick{t}: {air:?}"));
        }
        if live.substeps >= sim.settings.matter.max_substeps || !live.vmax.is_finite() || live.vmax > SPEED_GUARD_M_S {
            return Err(format!("guard at tick{t}: vmax{}, substeps{}", live.vmax, live.substeps));
        }
        if t % period != 0 {
            continue;
        }
        let q = live.read_particles_of()?;
        let contact = live.matter.spray_counts()?;
        let mut n_ej = 0;
        let mut peak = 0.0f32;
        for (p, _) in &q {
            if !p.iter().all(|v| v.is_finite()) {
                return Err("non-finite particle".into());
            }
            let v = p[2].hypot(p[3]);
            peak = peak.max(v);
            let dist = nozzle[1] - p[1];
            let side = (p[0] - nozzle[0]).abs();
            if t >= ticks / 2 && dist > 0.0 && dist < drop_m - 0.3 && p[3] < -0.6 * exit {
                let b = (dist / BIN_M) as usize;
                if b < bins.len() {
                    bins[b].push(p[0]);
                }
            }
            if p[1] < floor_m + 0.6 && side > WIDTH as f32 * s && (p[3] > EJECT_MIN_M_S || p[2].abs() > EJECT_MIN_M_S) {
                n_ej += 1;
                if t >= ticks / 2 {
                    ej_v.push(v);
                }
            }
        }
        if peak > SPEED_GUARD_M_S {
            return Err(format!("particle speed guard {peak}"));
        }
        let _ = writeln!(
            csv,
            "{t},{},{n_ej},{peak},{},{ms},{},{},{},{},{},{},{},{}",
            q.len(),
            live.substeps,
            contact.collisions,
            contact.ejected_parcels,
            contact.fallback_cells,
            air.dust_units,
            air.dust_deposited_units,
            dust_out,
            dust_injected,
            air.dust_refused
        );
        if t >= ticks / 2 {
            ej_n.push(n_ej);
            sampled_ms.push(ms);
        }
        if t == ticks / 2 || t + period >= ticks {
            let (w, h, rgba) = live.capture()?;
            jp_harness::media::png(&out.join(format!("{name}-{step}-{t}.png")), &jp_render::Image { w: w as usize, h: h as usize, rgba }, 1)?;
        }
    }
    std::fs::write(out.join(format!("{name}-{step}.csv")), csv).map_err(|e| e.to_string())?;
    println!("{name} step{step}, pressure{pressure_pa:.1}Pa, exit{exit:.3}m/s, nozzle {:?}m, floor{floor_m}m, drop{drop_m}m, pixel{s}m", nozzle);
    println!("distance_m  n  std_cm  extent_cm");
    for (i, b) in bins.iter().enumerate().filter(|(_, b)| b.len() >= 20) {
        let n = b.len() as f32;
        let mean = b.iter().sum::<f32>() / n;
        let std = (b.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt();
        let (lo, hi) = b.iter().fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
        println!("{:.2} {} {:.3} {:.3}", i as f32 * BIN_M + 0.5 * BIN_M, b.len(), std * 100.0, (hi - lo) * 100.0);
    }
    ej_v.sort_by(f32::total_cmp);
    let pick = |f: f32| ej_v.get(((ej_v.len() as f32 - 1.0) * f) as usize).copied().unwrap_or(0.0);
    let mean_n = ej_n.iter().sum::<u32>() as f32 / ej_n.len().max(1) as f32;
    let mean_ms = sampled_ms.iter().sum::<f64>() / sampled_ms.len().max(1) as f64;
    println!("ejecta mean{mean_n:.2}/sample, speed median{:.3} p90{:.3} max{:.3}m/s; waited tick{mean_ms:.3}ms", pick(0.5), pick(0.9), pick(1.0));
    println!("dust exact: injected{dust_injected} units, out{dust_out} units");
    Ok(())
}
