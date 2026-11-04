//! `cargo run --release -p jp-harness --features gpu --example rimtrace [width_px] [pressure_pa]`: where the hose's
//! particles appear against the round nozzle the viewer draws (pixel-game-4#68). For each aim, the first tick's
//! particles relative to the cursor's pixel centre, in pixels: along the aim and across it, how far each sits ahead of
//! the circle's rim at its line (0 on the rim), and how many start behind the rim or outside the nozzle's width.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;

/// The first tick's particles, in pixels, of a hose `width` pixels wide aimed `aim_deg` from the surface pixel (x, y).
fn first_tick(width: u32, aim_deg: f32, pressure_pa: f32, (x, y): (f32, f32)) -> Result<Vec<(f32, f32)>, String> {
    let (w, h) = (1225u32, 672u32);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let m = sim.table.id("water").ok_or("no water")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let input = Input { x, y, pour: true, width_px: width, material: m.0, aim_rad: aim_deg.to_radians(), pressure_pa, ..Input::default() };
    live.tick(dt, input)?;
    Ok(live.read_particles_of()?.iter().map(|(p, _)| (p[0] / s, p[1] / s)).collect())
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let width: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(24);
    let pressure_pa: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(2000.0);
    let at = (612.5, 300.5);
    // The nozzle's centre in world pixels: a one-pixel hose has its one line through it, so aimed down its x shows, and
    // aimed sideways its y.
    let cx = first_tick(1, 0.0, pressure_pa, at)?.first().ok_or("no particle")?.0;
    let cy = first_tick(1, 90.0, pressure_pa, at)?.first().ok_or("no particle")?.1;
    let c = (cx, cy);
    println!("centre {cx:.2}, {cy:.2} world px");
    for aim_deg in [0.0f32, 45.0, 90.0, 180.0, 270.0] {
        let q = first_tick(width, aim_deg, pressure_pa, at)?;
        let (sin, cos) = aim_deg.to_radians().sin_cos();
        let (along, across) = ((sin, -cos), (cos, sin));
        let r = 0.5 * width as f32;
        let (mut ahead_min, mut ahead_max, mut behind, mut wide, mut side_max) = (f32::MAX, f32::MIN, 0, 0, 0f32);
        for &(px, py) in &q {
            let (dx, dy) = (px - c.0, py - c.1);
            let (u, v) = (dx * along.0 + dy * along.1, dx * across.0 + dy * across.1);
            let rim = (r * r - v * v).max(0.0).sqrt();
            ahead_min = ahead_min.min(u - rim);
            ahead_max = ahead_max.max(u - rim);
            side_max = side_max.max(v.abs());
            behind += (u - rim < -1.0) as u32;
            wide += (v.abs() > r + 0.5) as u32;
        }
        println!(
            "aim {aim_deg:5.1}  n {:4}  ahead of the rim {ahead_min:6.2} to {ahead_max:6.2} px  across up to {side_max:5.2} px (r {r})  behind the rim {behind}  outside the width {wide}",
            q.len()
        );
    }
    Ok(())
}
