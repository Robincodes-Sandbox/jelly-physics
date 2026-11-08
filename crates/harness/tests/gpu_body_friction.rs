//! Body friction (`matter.body_friction`, ADR 0121, pixel-game-4#313) on the live GPU path. A steel plate launched
//! along a sand bed at the game scale stops near Coulomb's distance v^2 / (2 g tan(phi)) for the sand; with it off,
//! only ploughing stops it, several times further on.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, PixelRect};

/// The game scale's pixel, m (x2.5, ADR 0107).
const PIXEL_M: f32 = 0.0375;
/// The sand bed's depth, px.
const BED: i32 = 40;
/// The plate, px: 1.5 m by 34 cm of steel, 26 kPa (gpu_lock.rs).
const PLATE: (i32, i32) = (40, 9);
/// The launch, m/s.
const V0: f32 = 2.0;
/// How long the plate is followed, s.
const FOLLOW_S: f32 = 3.0;

/// How far the plate slid before it stopped and Coulomb's distance, m, the friction as given; None without a GPU.
fn slide(friction: bool) -> Option<(f32, f32)> {
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, PIXEL_M, PIXEL_M).ok()?;
    sim.settings.matter.body_friction = friction;
    let sand = sim.table.id("sand")?;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).ok()?;
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.place(WALL, WALL, WALL + SANDBOX_W, WALL + BED, sand.0);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let mut step = |sim: &mut jp_sim::Sim, live: &mut Live, ticks: u32| {
        for _ in 0..ticks {
            coupling.tick(sim, live, dt);
            live.tick(dt, Input::default()).expect("tick");
            live.wait().expect("wait");
        }
    };
    step(&mut sim, &mut live, hz);
    let steel = sim.table.id("steel")?;
    let (w, h) = PLATE;
    let x0 = WALL + SANDBOX_W / 4;
    let rect = PixelRect { x0, y0: WALL + BED, x1: x0 + w, y1: WALL + BED + h };
    let launch = jp_sim::Launch { vx_m_s: V0, ..Default::default() };
    sim.advance_with(&[Command::Body { material: steel, rect, launch }], |_, _, _, _| Ok::<_, String>(Default::default())).ok()?;
    let id = sim.bodies.iter().next().map(|(b, _)| b.id)?;
    let start = sim.bodies.get(id)?.1.x_m;
    let mut stop = f32::NAN;
    for _ in 0..(FOLLOW_S * hz as f32) as u32 {
        step(&mut sim, &mut live, 1);
        let p = sim.bodies.get(id)?.1;
        if p.vx_m_s.abs() < 0.01 {
            stop = p.x_m - start;
            break;
        }
    }
    let mu = (sim.table.get(sand)?.friction_angle_deg * jp_base::dmath::DEG).tan();
    let coulomb = V0 * V0 / (2.0 * sim.settings.gravity_m_s2 * mu);
    eprintln!("body friction {friction}: slid {stop:.3} m, Coulomb {coulomb:.3} m");
    Some((stop, coulomb))
}

#[test]
fn a_plate_launched_on_sand_stops_near_the_coulomb_distance() {
    let Some((d, coulomb)) = slide(true) else { return };
    // 1.06 measured (docs/plans/bodyfriction.md); ploughing adds a little to the base's friction.
    assert!(d > 0.8 * coulomb && d < 1.3 * coulomb, "slid {d:.3} m against Coulomb's {coulomb:.3} m");
}

#[test]
fn with_body_friction_off_only_ploughing_stops_it() {
    let Some((d, coulomb)) = slide(false) else { return };
    // 6.1 measured; NaN when it was still going after FOLLOW_S.
    assert!(d.is_nan() || d > 3.0 * coulomb, "slid {d:.3} m against Coulomb's {coulomb:.3} m");
}
