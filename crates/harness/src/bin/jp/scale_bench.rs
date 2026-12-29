//! `jp bench scale [areas,...] [fills,...] [mixes,...]`: how a tick's cost grows with the box and with what is in it
//! (pixel-game-4#515), for choosing what a slow phone gets. Areas are thousands of play pixels (88 is the desktop's
//! 400 by 220, 48 the page's cap on a phone), fills a percentage of the box, mixes `water`, `sand`, `three` (water, sand
//! and honey) or `eight`. The matter starts piled against the left wall and falls, so it is moving, not asleep.
//! One row a run, over seconds one to four: wall ms a tick, middle and 95th percentile, the wait for the GPU included,
//! and of the middle the share spent recording it on the processor.
//! `--friction n`, `--viscosity n`, `--pressure n` and `--correction n` change that solver's fixed steps.

use jp_gpu::{Input, Live};
use jp_harness::run::commands_at;
use jp_harness::scenes::{PLAY_PIXEL_M, WALL};
use jp_materials::Table;
use jp_sim::{Command, PixelRect};
use std::process::ExitCode;
use std::time::Instant;

/// A tick past this many ms stops the run: the next size up would be slower still.
const STOP_MS: f64 = 120.0;

fn mix(name: &str) -> Result<&'static [&'static str], String> {
    Ok(match name {
        "water" => &["water"],
        "sand" => &["sand"],
        "three" => &["water", "sand", "honey"],
        "eight" => &["water", "sand", "honey", "lava", "oil", "gravel", "snow", "mercury"],
        _ => return Err(format!("no mix {name}")),
    })
}

pub(crate) fn run(a: &[String]) -> Result<ExitCode, String> {
    let flag = |name: &str| a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).map(|x| x.parse::<u32>().map_err(|e| format!("{name}: {e}"))).transpose();
    let first = a.iter().position(|x| x.starts_with("--")).unwrap_or(a.len());
    let list = |i: usize, d: &'static str| a[..first].get(i).map_or(d, |x| x.as_str()).split(',').collect::<Vec<_>>();
    let numbers = |i, d| list(i, d).iter().map(|x| x.parse::<i32>().map_err(|e| format!("{x}: {e}"))).collect::<Result<Vec<_>, _>>();
    for name in list(2, "water,sand,three") {
        let set = mix(name)?;
        for &area in &numbers(0, "12,24,48,88")? {
            for &fill in &numbers(1, "0,15,30,60")? {
                // The desktop's shape, 400 by 220.
                let h = (f64::from(area.clamp(8, 176)) * 1000.0 * 220.0 / 400.0).sqrt();
                let (w, h) = ((h * 400.0 / 220.0).round() as i32, h.round() as i32);
                let table = Table::builtin().map_err(|e| e.0)?;
                let (mut sim, sc) = jp_scene::start::new_sandbox_with(w, h, PLAY_PIXEL_M, PLAY_PIXEL_M, table)?;
                for (at, to) in [
                    (&mut sim.settings.matter.friction_iterations, flag("--friction")?),
                    (&mut sim.settings.gpu.viscosity_sweeps, flag("--viscosity")?),
                    (&mut sim.settings.gpu.pcg_iterations, flag("--pressure")?),
                    (&mut sim.settings.gpu.correction_iterations, flag("--correction")?),
                ] {
                    *at = to.unwrap_or(*at);
                }
                let mut c = commands_at(&sc, 0);
                // Upright bands across the left two thirds, as high as the fill asks.
                let (wide, high) = (w * 2 / 3, h * fill.clamp(0, 60) * 3 / 200);
                for k in 0..if high > 0 { wide / 8 } else { 0 } {
                    let id = set[k as usize % set.len()];
                    let material = sim.table.id(id).ok_or(format!("no {id}"))?;
                    c.push(Command::Fill { material, rect: PixelRect { x0: WALL + k * 8, y0: WALL, x1: WALL + (k + 1) * 8, y1: WALL + high } });
                }
                sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
                let mut live = Live::headless(w as u32 * 2, h as u32 * 2, &sim.world, &sim.table, &sim.settings, 20_000)?;
                live.show(&jp_harness::look::gpu_look(&sim, sc.view));
                let hz = sim.settings.tick_hz;
                let (mut all, mut host, mut subs) = (Vec::new(), Vec::new(), 0);
                for t in 0..4 * hz {
                    let from = Instant::now();
                    live.tick(1.0 / hz as f32, Input::default())?;
                    let recorded = from.elapsed().as_secs_f64() * 1e3;
                    live.wait()?;
                    let ms = from.elapsed().as_secs_f64() * 1e3;
                    if t > 5 && ms > STOP_MS {
                        return Err(format!("{name} {w} by {h}, {fill}% full: stopped at tick {t}, {ms:.0} ms"));
                    }
                    if t >= hz {
                        (all.push(ms), host.push(recorded));
                        subs += live.substeps;
                    }
                }
                let n = all.len();
                (all.sort_by(f64::total_cmp), host.sort_by(f64::total_cmp));
                println!(
                    "{name:<6} {w:>4} by {h:<3} {fill:>3}% {:>6} parts  {:>4.2} sub {:>4} disp/sub  ms a tick: middle {:>5.2}  p95 {:>5.2}  recording {:.2}",
                    live.particles(), f64::from(subs) / n as f64, live.matter.dispatches_per_substep(), all[n / 2], all[n * 95 / 100], host[n / 2]
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
