//! ADR 0175 (#503). A cut belongs to the current pixels, even on the
//! first tick after the supporting ground disappears.
#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_materials::Table;
use jp_scene::start::{commands_at, new_sandbox_with};

const S: f32 = 0.0375;

fn tank() -> Option<(Live, f32, u16)> {
    let (mut sim, scene) = new_sandbox_with(152, 120, S, S, Table::builtin().unwrap()).unwrap();
    sim.advance_with(&commands_at(&scene, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = Live::headless(160, 124, &sim.world, &sim.table, &sim.settings, 12_000).inspect_err(|e| eprintln!("no GPU here: {e}")).ok()?;
    live.show(&jp_scene::look::gpu_look(&sim, scene.view));
    Some((live, 1.0 / sim.settings.tick_hz as f32, sim.table.id("sand").unwrap().0))
}

fn advance(live: &mut Live, dt: f32) {
    live.tick(dt, Input::default()).unwrap();
    live.wait().unwrap();
    assert!(live.vmax < 40.0 && live.substeps < 24);
}

#[test]
fn clearing_a_shelf_leaves_every_grain() {
    let Some((mut live, dt, sand)) = tank() else { return };
    live.paint_ground(46, 42, 68, 4, &[Some([80; 3]); 68 * 4]);
    live.place(64, 46, 96, 68, sand);
    for _ in 0..59 {
        advance(&mut live, dt);
    }
    let before = live.read_particles().unwrap();
    assert_eq!(before.len(), 704);
    let overlap = |q: &&[f32; 4]| (46.0..114.0).contains(&(q[0] / S)) && (42.0..46.0).contains(&(q[1] / S));
    assert_eq!(before.iter().filter(overlap).count(), 0);
    live.set_ground(46, 42, 68, 4, &[None; 68 * 4]);
    live.erase(46, 42, 114, 46);
    advance(&mut live, dt);
    let after = live.read_particles().unwrap();
    eprintln!("tick 59 {}, 60 {}, entering {}", before.len(), after.len(), after.iter().filter(overlap).count());
    assert_eq!(after.len(), before.len());
    for _ in 0..60 {
        advance(&mut live, dt);
    }
    let rest = live.read_particles().unwrap();
    assert_eq!(rest.len(), before.len());
    assert!(rest.iter().all(|q| q[1] < 42.0 * S), "shelf did not fall");
}

#[test]
fn moving_selection_cannot_escape_the_brush() {
    let Some((mut live, dt, sand)) = tank() else { return };
    live.place(52, 85, 108, 86, sand);
    for _ in 0..16 {
        advance(&mut live, dt);
    }
    let before = live.read_particles().unwrap();
    assert_eq!(before.len(), 56);
    let y = (before[0][1] / S).floor() as i32;
    let count = before.iter().filter(|p| (p[1] / S).floor() as i32 == y && p[0] < 80.0 * S).count();
    assert!(count > 0);
    live.erase(4, y, 80, y + 1);
    live.erase(4, y, 80, y + 1); // overlapping strokes must count each grain once
    advance(&mut live, dt);
    let after = live.read_particles().unwrap();
    eprintln!("moving row {} selected {count}, left {}", before.len(), after.len());
    assert_eq!(after.len(), before.len() - count);
}

#[test]
#[ignore = "waited timings, run alone on an idle GPU"]
fn brush_cost() {
    let Some((mut live, dt, sand)) = tank() else { return };
    live.place(4, 4, 156, 68, sand);
    for _ in 0..90 {
        advance(&mut live, dt);
    }
    let mut us = [Vec::new(), Vec::new()];
    for i in 0..240 {
        let edit = (i / 16) % 2;
        let start = std::time::Instant::now();
        if edit != 0 {
            live.erase(40, 88, 120, 95);
        }
        advance(&mut live, dt);
        us[edit].push(start.elapsed().as_micros());
    }
    assert_eq!(live.read_particles().unwrap().len(), 152 * 64);
    for (edit, mut group) in us.into_iter().enumerate() {
        group.sort_unstable();
        eprintln!("edit {edit} n={} median={} us p95={} us", group.len(), group[group.len() / 2], group[group.len() * 95 / 100]);
    }
}

#[test]
fn mixed_brush_drain_and_kick_keep_their_own_targets() {
    let Some((mut live, dt, sand)) = tank() else { return };
    // Two rows poured on the same tick as the brush, one of each material.
    live.place(48, 40, 80, 41, sand);
    live.place(80, 40, 112, 41, 0);
    live.erase(48, 38, 56, 43);
    assert!(live.erase_material(72, 38, 112, 43, sand));
    assert!(live.kick(56, 38, 72, 43, 1., 0.));
    advance(&mut live, dt);
    let p = live.read_particles_of().unwrap();
    assert_eq!(p.iter().filter(|(_, m)| *m != sand).count(), 32);
    assert_eq!(p.len(), 48);
    assert!(p.iter().filter(|(_, m)| *m == sand).all(|(q, _)| q[2] == 1.0));
}
