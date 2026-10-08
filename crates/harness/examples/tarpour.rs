//! `cargo run --release -p jp-harness --features gpu --example tarpour [material] [pour_s] [rest_s] [out_dir]
//! [pressure_pa] [aim_deg]`: the
//! viewer's pour of a thick liquid (tar by default) onto the sandbox's floor on the live GPU path, headless. Every
//! half second: the pile's height and width, its mean height, the fastest particle, the share moving up, and the
//! spread of horizontal speed within each column (a viscous pile moves as one; a ragged field is a bad solve).
//! Writes a still every second to `out_dir` (default /tmp/tarpour). With a pressure, the hose (ADR 0051) aimed
//! `aim_deg` from straight down; the wall time a tick is printed too.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map_or("tar", String::as_str);
    let pour_s: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let rest_s: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let out = a.get(4).map_or("/tmp/tarpour", String::as_str);
    let pressure_pa: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let aim_rad = a.get(6).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id(name).ok_or("no such material")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let s = sim.settings.pixel_size_m;
    let half = hz / 2;
    let steps = ((pour_s + rest_s) * 2.0) as u32;
    for k in 0..steps {
        let t = (k + 1) as f32 * 0.5;
        let input = Input { x: w as f32 * 0.5, y: h as f32 * 0.3, pour: t <= pour_s, push: false, width_px: 32, rows: None, material: m.0, aim_rad, pressure_pa, ..Input::default() };
        let mut sub = 0;
        let t0 = std::time::Instant::now();
        for _ in 0..half {
            live.tick(dt, input)?;
            sub += live.substeps;
        }
        let ms = t0.elapsed().as_secs_f64() * 1e3 / f64::from(half);
        let q = live.read_particles_of()?;
        let ids: Vec<[f32; 4]> = q.iter().filter(|(_, mm)| *mm == m.0).map(|(v, _)| *v).collect();
        let n = ids.len().max(1) as f32;
        let (mut top, mut lo, mut hi, mut ymean, mut up, mut vmax) = (0f32, f32::MAX, f32::MIN, 0f32, 0usize, 0f32);
        let mut xmean = 0f32;
        // Columns 4 px wide: the spread of vx about the column's mean, mass weighted equally.
        let mut cols: std::collections::BTreeMap<i32, (f32, f32, f32)> = Default::default();
        for &[px, py, vx, vy] in &ids {
            let (x, y) = (px / s, py / s);
            top = top.max(y);
            lo = lo.min(x);
            hi = hi.max(x);
            ymean += y / n;
            xmean += x / n;
            let v = vx.hypot(vy);
            vmax = vmax.max(v);
            if vy > 0.02 {
                up += 1;
            }
            let c = cols.entry((x / 4.0).floor() as i32).or_default();
            c.0 += 1.0;
            c.1 += vx;
            c.2 += vx * vx;
        }
        let ragged = cols.values().map(|&(c, sx, sxx)| (sxx / c - (sx / c).powi(2)).max(0.0).sqrt()).fold(0f32, f32::max);
        println!(
            "{t:5.1} s {} n {:6} sub {:3.1} top {top:6.1} px width {:6.1} px mean_x {xmean:6.1} mean_y {ymean:6.1} vmax {vmax:5.2} m/s up {:5.1} % ragged_vx {ragged:5.3} m/s {ms:5.2} ms",
            if t <= pour_s { "pour" } else { "rest" },
            ids.len(),
            sub as f32 / half as f32,
            (hi - lo).max(0.0),
            100.0 * up as f32 / n,
        );
        if k % 2 == 1 {
            let (cw, ch, rgba) = live.capture()?;
            media::png(Path::new(&format!("{out}/t{:04.1}.png", t)), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
        }
    }
    Ok(())
}
