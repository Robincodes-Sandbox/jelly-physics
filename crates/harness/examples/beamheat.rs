//! `cargo run --release -p jp-harness --features gpu --example beamheat [power_w] [diameter_mm] [seconds]`: the laser
//! (pixel-game-4#111) held straight down on a bed of sand on the live GPU path, headless, handed to the heat pass as
//! the game hands it (a ray a pixel across the beam, the slab's share P min(1, s/d)). Each half second: the heat the
//! sand holds over 20 C against the heat the pass took and the heat the guard clipped, the hottest sand, and how many
//! particles and how deep are warmed past 100 C; at the end the mean rise of the lit column against P t / (rho c V).
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let power: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(1.0e7);
    let dia_m: f32 = a.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0) * 1e-3;
    let secs: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let row = sim.table.get(sand).ok_or("no sand row")?.clone();
    let deep = 40;
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: sand, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + deep } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let (w, h) = (1225u32, 672u32);
    let mut live = Live::headless(w, h, &sim.world, &sim.table, &sim.settings, 200_000)?;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let s = sim.settings.pixel_size_m;
    let still = Input::default();
    for _ in 0..hz {
        live.tick(dt, still)?;
    }
    live.matter.collect_heat()?;
    live.matter.take_beam_j();
    let mut p = sim.world.particles.clone();
    live.matter.read_particles(&mut p)?;
    let top = p.y_m.iter().zip(&p.material).filter(|&(_, &m)| m == sand.0).map(|(&y, _)| y).fold(f32::MIN, f32::max);
    // The game's rays: one a pixel across the beam, at most 16, the slab's share split between them.
    let slab = power * (s / dia_m).min(1.0);
    let n = ((dia_m / s).round() as usize).clamp(1, 16);
    let width_px = (dia_m / s).max(1.0);
    let gap = if n > 1 { (width_px - 1.0) / (n - 1) as f32 } else { 0.0 };
    let xm = (WALL as f32 + 0.5 * SANDBOX_W as f32) * s;
    let q = slab * dt / n as f32;
    println!("P {power:.3e} W over {:.0} mm: slab {slab:.3e} W, {n} rays, {q:.1} J a ray a tick; sand top {top:.3} m", dia_m * 1e3);
    let held = |p: &jp_world::Particles| -> f64 {
        p.enthalpy_j_kg.iter().zip(&p.mass_kg).zip(&p.material).filter(|&(_, &m)| m == sand.0).map(|((&e, &k), _)| f64::from(e) * f64::from(k)).sum()
    };
    let h0 = held(&p);
    let (mut asked, mut took, mut clip) = (0.0f64, 0.0f64, 0.0f64);
    let ticks = (secs * hz as f32).round() as u32;
    for t in 1..=ticks {
        for k in 0..n {
            let off = (k as f32 - 0.5 * (n - 1) as f32) * gap;
            live.beam(xm + off * s, top + 0.5 * s, [0.0, -1.0], q);
            asked += f64::from(q);
        }
        live.tick(dt, still)?;
        live.matter.collect_heat()?;
        clip += live.matter.heat_clamp_j()[0];
        took += live.matter.take_beam_j();
        if t % (hz / 2) == 0 || t == ticks {
            live.matter.read_particles(&mut p)?;
            let temps: Vec<(f32, f32, f32)> =
                (0..p.x_m.len()).filter(|&i| p.material[i] == sand.0).map(|i| (p.x_m[i], p.y_m[i], row.temperature_at(p.enthalpy_j_kg[i]))).collect();
            let hot: Vec<_> = temps.iter().filter(|t| t.2 > 100.0).collect();
            let hottest = temps.iter().map(|t| t.2).fold(f32::MIN, f32::max);
            if t == ticks {
                // The lit volume is the warmed particles' (past 100 C); P t eps / (rho c V) against their mean rise.
                let kg: f64 = (0..p.x_m.len())
                    .filter(|&i| p.material[i] == sand.0 && row.temperature_at(p.enthalpy_j_kg[i]) > 100.0)
                    .map(|i| f64::from(p.mass_kg[i]))
                    .sum();
                let v = kg / f64::from(row.density_kg_m3);
                let want = asked * f64::from(row.emissivity) / (f64::from(row.density_kg_m3 * row.specific_heat_j_kg_k) * v);
                let rise = hot.iter().map(|t| f64::from(t.2) - 20.0).sum::<f64>() / hot.len().max(1) as f64;
                println!("lit volume {:.3e} m3: P t eps / (rho c V) {want:.0} K, mean rise of the lit sand {rise:.0} K", v);
            }
            let depth = hot.iter().map(|t| top - t.1).fold(0.0f32, f32::max);
            println!(
                "{:4.2} s  asked {:9.0} J  took {:9.0} J  sand holds {:9.0} J  guard clipped {:9.0} J  hottest {hottest:6.0} C  {} past 100 C, {:.1} cm deep",
                t as f32 * dt,
                asked * f64::from(row.emissivity),
                took,
                held(&p) - h0,
                clip,
                hot.len(),
                depth * 100.0
            );
        }
    }
    Ok(())
}
