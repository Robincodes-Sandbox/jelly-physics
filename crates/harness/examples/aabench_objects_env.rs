//! ADR 0096: one bounded GPU heat exchange, its paired energy and asynchronous acknowledgement.
use jp_gpu::{EnvironmentRequest, Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use jp_sim::{Command, PixelRect};

fn main() -> Result<(), String> {
    let (mut sim, scene) = new_sim(SceneId::Sandbox, 0.0075)?;
    sim.settings.gravity_m_s2 = 0.0;
    sim.settings.air.cell = 0;
    sim.settings.heat.air_w_m2_k = 0.0;
    let lava = sim.table.id("lava").ok_or("no lava")?;
    let mut commands = commands_at(&scene, 0);
    commands.push(Command::Fill { material: lava, rect: PixelRect { x0: 100, y0: 100, x1: 120, y1: 120 } });
    sim.advance_with(&commands, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(400, 300, &sim.world, &sim.table, &sim.settings, 10_000)?;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let mut parts = sim.world.particles.clone();
    live.tick(dt, Input::default())?;
    live.wait()?;
    live.matter.read_particles(&mut parts)?;
    let held = |p: &jp_world::Particles| p.enthalpy_j_kg.iter().zip(&p.mass_kg).map(|(&h, &m)| f64::from(h) * f64::from(m)).sum::<f64>();
    let before = held(&parts);
    let r = EnvironmentRequest {
        id: 7,
        x_m: 110.0 * 0.0075,
        y_m: 110.0 * 0.0075,
        cos: 1.0,
        sin: 0.0,
        half_length_m: 0.03,
        half_width_m: 0.02,
        casing_k: 293.15,
        capacity_j_k: 69.0,
        conductance_dt_j_k: 1.0,
        surface_area_dt_m2_s: 0.0,
        reply: [0.0; 5],
    };
    assert!(live.queue_environment(&[r]));
    assert!(!live.queue_environment(&[r]), "in-flight batch must not be overwritten");
    live.tick(dt, Input::default())?;
    live.wait()?;
    let mut reply = None;
    for _ in 0..16 {
        if let Some(rows) = live.take_environment() {
            reply = Some(rows);
            break;
        }
        live.wait()?;
    }
    let rows = reply.ok_or("environment acknowledgement did not arrive")?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 7);
    let gained = f64::from(rows[0].reply[0]);
    assert!(gained > 0.0 && gained.is_finite(), "no heat from lava: {rows:?}");
    assert!(live.take_environment().is_none(), "acknowledgement consumed twice");
    live.matter.collect_heat()?;
    live.matter.read_particles(&mut parts)?;
    let after = held(&parts);
    let outside = live.matter.heat_to_air_j() + live.matter.heat_clamp_j().iter().sum::<f64>();
    let error = after + gained + outside - before;
    println!("lava heat before {before:.6} J, after {after:.6} J; object gained {gained:.6} J, outside {outside:.6} J, error {error:.6} J");
    assert!(error.abs() < 0.1, "paired exchange failed: {error} J");
    assert!(live.substeps < sim.settings.matter.max_substeps);
    Ok(())
}
