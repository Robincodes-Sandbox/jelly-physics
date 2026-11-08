//! The bearing lock (`matter.bearing_lock`, ADR 0119) on the live GPU path. A steel plate on a sand bed at the game
//! scale is held still within capacity, every column under it a footing that holds; with no body on the grains the
//! lock finds no footing and the grains move bit for bit as with it off.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::Sim;

/// The game scale's pixel, m (x2.5, ADR 0107).
const PIXEL_M: f32 = 0.0375;
/// The sand bed's depth, px.
const BED: i32 = 40;
/// The plate, px: 1.5 m by 34 cm of steel, 26 kPa, a tenth of its Terzaghi capacity on this sand.
const PLATE: (i32, i32) = (40, 9);

/// A sandbox at x2.5 with the sand bed placed in the live solver, the lock as given; None without a GPU.
fn bed(lock: bool) -> Option<(Sim, Live)> {
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, PIXEL_M, PIXEL_M).unwrap();
    sim.settings.matter.bearing_lock = lock;
    sim.settings.matter.body_friction = lock;
    let sand = sim.table.id("sand").unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.place(WALL, WALL, WALL + SANDBOX_W, WALL + BED, sand.0);
    Some((sim, live))
}

/// The lock's reading: footing columns, those holding, locked cells.
type Reading = (u32, u32, u32);

fn step(sim: &mut Sim, live: &mut Live, coupling: &mut Coupling, ticks: u32) {
    let dt = 1.0 / sim.settings.tick_hz as f32;
    for _ in 0..ticks {
        coupling.tick(sim, live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
    }
}

#[test]
fn the_lock_holds_a_plate_on_sand_with_every_column_under_it_a_footing() {
    let Some((mut sim, mut live)) = bed(true) else { return };
    let hz = sim.settings.tick_hz;
    let mut coupling = Coupling::default();
    step(&mut sim, &mut live, &mut coupling, hz);
    let steel = sim.table.id("steel").unwrap();
    let (w, h) = PLATE;
    let id = sim.add_shape(steel, WALL + SANDBOX_W / 2 - w / 2, WALL + BED + 1, w, h, &vec![true; (w * h) as usize]).unwrap();
    step(&mut sim, &mut live, &mut coupling, 3 * hz);
    let y0 = sim.bodies.get(id).map(|(_, p)| p.y_m).unwrap();
    let (feet, holding, cells) = live.matter.lock_reading().expect("the lock is on");
    step(&mut sim, &mut live, &mut coupling, hz);
    let (_, p) = sim.bodies.get(id).unwrap();
    let sink_px = (WALL + BED) as f32 - p.y_m / PIXEL_M;
    // The grid's cells are two pixels across.
    assert!(feet as i32 >= w / 2 - 1 && holding as i32 >= w / 2 - 1, "footing columns {feet}, holding {holding}, under a plate {w} px wide");
    assert!(cells > 0, "no cell locked under the plate");
    assert!(sink_px < 2.0, "the plate sank {sink_px:.2} px");
    assert!((p.y_m - y0).abs() < 0.001 && p.vy_m_s.abs() < 0.001, "the plate moved {:.4} m in the last second, vy {:.4}", p.y_m - y0, p.vy_m_s);
}

#[test]
fn with_no_body_the_lock_finds_no_footing_and_the_grains_move_bit_for_bit() {
    let run = |lock: bool| -> Option<(Vec<[u32; 4]>, Option<Reading>)> {
        let (mut sim, mut live) = bed(lock)?;
        let mut coupling = Coupling::default();
        let half = sim.settings.tick_hz / 2;
        step(&mut sim, &mut live, &mut coupling, half);
        // Sorted: the particles' order in the buffer is not the world's.
        let mut bits: Vec<[u32; 4]> = live.read_particles().unwrap().iter().map(|q| q.map(f32::to_bits)).collect();
        bits.sort_unstable();
        Some((bits, live.matter.lock_reading()))
    };
    let (Some((off, none)), Some((on, reading))) = (run(false), run(true)) else { return };
    assert_eq!(none, None, "the lock read back while off");
    assert_eq!(reading, Some((0, 0, 0)), "a footing with no body");
    assert_eq!(off.len(), on.len());
    assert!(off == on, "{} of {} particles differ", off.iter().zip(&on).filter(|(a, b)| a != b).count(), off.len());
}
