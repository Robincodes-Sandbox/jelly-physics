//! `cargo run --release -p jp-harness --features gpu --example firestrip <lava|oil|water> [seconds]`: the air (ADR
//! 0052) on the live GPU path, headless, in the sandbox at 1.5 cm. `lava` pours a hot pool and leaves it; `oil` and
//! `water` lay a pool 40 px deep and hold the heat tool on its surface for the first third of the run. Each second:
//! the particles by material, the air's hottest cell, heat, fuel vapour, oxygen, soot, steam, the fuel burning and the
//! air's fastest speed. Writes four frames stacked to `public/fire/<setup>.png`.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SceneId, SANDBOX_W, WALL};
use jp_render::Image;
use jp_sim::{Command, PixelRect};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let setup = a.get(1).map_or("oil", String::as_str).to_string();
    let secs: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(12);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let name = match setup.as_str() {
        "lava" | "oil" | "water" => setup.as_str(),
        _ => return Err(format!("{setup}: lava, oil or water")),
    };
    let mat = sim.table.id(name).ok_or("no such material")?;
    let mut c = commands_at(&sc, 0);
    let rect = if name == "lava" {
        PixelRect { x0: WALL + SANDBOX_W / 2 - 40, y0: WALL, x1: WALL + SANDBOX_W / 2 + 40, y1: WALL + 30 }
    } else {
        PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + 40 }
    };
    c.push(Command::Fill { material: mat, rect });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 200_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let still = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, ..Input::default() };
    let mut p = sim.world.particles.clone();
    let mut frames: Vec<Image> = Vec::new();
    let shots = [secs / 4, secs / 2, 3 * secs / 4, secs - 1];
    for sec in 0..secs {
        for _ in 0..hz {
            if name != "lava" && sec < secs / 3 {
                live.warm(w as f32 * 0.5, h as f32 * 0.8, 24, 1.0);
            }
            live.tick(dt, still)?;
        }
        live.matter.read_particles(&mut p)?;
        // The solver's own count: particles that boiled away have left it, the copy keeps its length.
        let np = live.particles() as usize;
        let mut by: Vec<String> = Vec::new();
        for id in 1..=sim.table.len() as u16 {
            let n = p.material.iter().take(np).filter(|&&m| m == id).count();
            if n > 0 {
                by.push(format!("{} {n}", sim.table.get(jp_materials::MaterialId(id)).map_or("?", |m| m.name.as_str())));
            }
        }
        let r = live.matter.air()?;
        let g = |k: f64| k * 1e3;
        println!(
            "{sec:2} s [{}] air hottest {:7.1} C heat {:8.1} J fuel {:7.3} g O2 used {:7.3} g soot {:6.3} g steam {:7.3} g burning {:6.3} g/s fastest {:5.2} m/s non-finite {} vmax {:.2}",
            by.join(", "),
            r.hottest_c,
            r.heat_j,
            g(r.kg[0]),
            g(r.kg[1]),
            g(r.kg[2]),
            g(r.kg[3]),
            g(r.burning_kg_s),
            r.fastest_m_s,
            r.non_finite,
            live.vmax
        );
        if shots.contains(&sec) {
            let (cw, ch, rgba) = live.capture()?;
            frames.push(Image { w: cw as usize, h: ch as usize, rgba });
        }
    }
    std::fs::create_dir_all("public/fire").map_err(|e| e.to_string())?;
    let refs: Vec<&Image> = frames.iter().collect();
    media::png(Path::new(&format!("public/fire/{name}.png")), &media::stack(&refs, 4), 1)
}
