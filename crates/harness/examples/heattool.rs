//! `cargo run --release -p jp-harness --features gpu --example heattool [seconds]`: the viewer's heat tool (ADR 0048)
//! on the live GPU path, headless. A pool in the sandbox, warmed on the left and cooled on the right for `seconds`,
//! then left; each second the hottest and coldest water, the pool's mean, and the energy the tool put in against the
//! pool's enthalpy. Writes the temperature view to `public/heat/tool.png`.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let secs: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(3);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let water = sim.table.id("water").ok_or("no water")?;
    let w_row = sim.table.get(water).ok_or("no water row")?.clone();
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + 40 } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 200_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.set_temperature_view(true);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let still = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, ..Input::default() };
    // The pool's surface sits at about 0.8 of the canvas down; the tool on it, 48 px across.
    let (yy, xl, xr) = (h as f32 * 0.8, w as f32 * 0.3, w as f32 * 0.7);
    let mut p = sim.world.particles.clone();
    for sec in 0..secs + 3 {
        // One pointer, one tool a tick: warm and cool take turns.
        for n in 0..hz {
            if sec < secs {
                if n % 2 == 0 { live.warm(xl, yy, 48, 1.0) } else { live.warm(xr, yy, 48, -1.0) }
            }
            live.tick(dt, still)?;
        }
        live.matter.read_particles(&mut p)?;
        let t: Vec<f32> = p.enthalpy_j_kg.iter().map(|&h| w_row.temperature_at(h)).collect();
        let (lo, hi) = t.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        let mean = t.iter().sum::<f32>() / t.len().max(1) as f32;
        let bad = t.iter().filter(|x| !x.is_finite()).count();
        println!(
            "{sec:2} s {} np {:6} coldest {lo:7.2} C hottest {hi:7.2} C mean {mean:6.3} C non-finite {bad} vmax {:.3}",
            if sec < secs { "tool" } else { "rest" },
            t.len(),
            live.vmax
        );
        if sec + 1 == secs {
            let (cw, ch, rgba) = live.capture()?;
            std::fs::create_dir_all("public/heat").map_err(|e| e.to_string())?;
            media::png(Path::new("public/heat/tool.png"), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
        }
    }
    Ok(())
}
