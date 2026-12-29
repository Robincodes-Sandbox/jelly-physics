//! What a visitor can do to the live solver at a bad moment (pixel-game-4#515): fill the particle store, clear or undo
//! while matter flies, and run on a computer too slow to hand back its readings in time.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_H, SANDBOX_W, SceneId, WALL};

const S: f32 = 0.015;
const DT: f32 = 1.0 / 60.0;

/// A sandbox with room for `extra` particles; the material's id. None without a GPU.
fn sandbox(extra: u32, material: &str) -> Option<(Live, u16)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, S).unwrap();
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let id = sim.table.id(material).unwrap().0;
    Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, extra).ok().map(|l| (l, id))
}

/// How many particles there are and the fastest, m/s; every one finite and inside the walls and floor.
fn sound(live: &Live, what: &str) -> (usize, f32) {
    live.wait().unwrap();
    let parts = live.read_particles().unwrap();
    let mut top = 0.0f32;
    for [x, y, vx, vy] in &parts {
        assert!([x, y, vx, vy].iter().all(|v| v.is_finite()), "{what}: a particle is not finite");
        let (i, j) = (x / S, y / S);
        // A pixel deep in the floor or a side wall. Matter thrown over a wall's top falls outside it, which is allowed.
        let (l, r) = (WALL as f32, (WALL + SANDBOX_W) as f32);
        let side = j < (WALL + SANDBOX_H) as f32 && ((1.0..l - 1.0).contains(&i) || (r + 1.0..r + l - 1.0).contains(&i));
        let floor = (l..r).contains(&i) && j < l - 1.0;
        assert!(!floor && !side, "{what}: a particle in the wall at {i}, {j}");
        top = top.max(vx.hypot(*vy));
    }
    (parts.len(), top)
}

/// A block of water kicked to (`vx`, `vy`) m/s.
fn thrown(live: &mut Live, water: u16, vx: f32, vy: f32) {
    live.place(60, 60, 160, 120, water);
    live.tick(DT, Input::default()).unwrap();
    assert!(live.kick(50, 50, 170, 130, vx, vy));
}

#[test]
fn a_full_store_takes_no_more_and_stays_sound() {
    let Some((mut live, water)) = sandbox(3_000, "water") else { return };
    for k in 0..40 {
        live.place(WALL + 20, 60 + k % 60, WALL + 220, 61 + k % 60, water);
        live.tick(DT, Input::default()).unwrap();
    }
    let (full, _) = sound(&live, "full");
    assert!(full <= live.matter.capacity() as usize, "{full} past the store");
    for _ in 0..60 {
        live.place(WALL + 20, SANDBOX_H - 20, WALL + 220, SANDBOX_H - 18, water);
        live.tick(DT, Input::default()).unwrap();
    }
    let (after, _) = sound(&live, "held full");
    assert_eq!(after, full, "a full store gained or lost matter");
}

#[test]
fn clear_while_matter_flies_leaves_nothing() {
    let Some((mut live, water)) = sandbox(20_000, "water") else { return };
    thrown(&mut live, water, 30.0, 0.0);
    for _ in 0..5 {
        live.tick(DT, Input::default()).unwrap();
    }
    live.reset();
    for _ in 0..10 {
        live.tick(DT, Input::default()).unwrap();
    }
    assert_eq!(sound(&live, "cleared").0, 0);
    live.tick(DT, Input::default()).unwrap();
    assert_eq!(live.particles(), 0, "the count from before the clear came back");
}

#[test]
fn undo_into_fast_matter_steps_finely_from_the_first_tick() {
    let Some((mut live, water)) = sandbox(20_000, "water") else { return };
    thrown(&mut live, water, 0.0, -30.0);
    for _ in 0..4 {
        live.tick(DT, Input::default()).unwrap();
        live.wait().unwrap();
    }
    assert!(live.request_pore(1));
    live.wait().unwrap();
    let (_, parts, states, n) = live.take_snapshot_raw().unwrap();
    live.tick(DT, Input::default()).unwrap();
    let (carried_on, speed) = (live.substeps, live.vmax);
    // Everything at rest, then back; the last reading of the resting world is still on its way.
    live.reset();
    for _ in 0..5 {
        live.tick(DT, Input::default()).unwrap();
    }
    let same: Vec<u16> = (0..256).collect();
    assert_eq!(live.load_snapshot_raw(&parts, &states, &same).unwrap().0, n);
    let mut steps = Vec::new();
    for _ in 0..4 {
        live.wait().unwrap();
        live.tick(DT, Input::default()).unwrap();
        steps.push(live.substeps);
    }
    eprintln!("carried on at {carried_on} substeps, {speed:.1} m/s, undone into {steps:?}");
    assert!(steps[0] >= carried_on && steps[1] + 1 >= carried_on, "{steps:?} against {carried_on}");
    assert_eq!(sound(&live, "undone").0, n as usize);
}

#[test]
fn late_readings_do_not_lose_matter() {
    // A hard splash and a soft one leave over the walls; a plain fall stays in the box and must keep every particle.
    for (v, all) in [(-30.0, false), (-4.0, false), (0.0, true)] {
        for wait in [true, false] {
            let Some((mut live, water)) = sandbox(20_000, "water") else { return };
            live.place(60, 60, 160, 120, water);
            live.tick(DT, Input::default()).unwrap();
            assert!(v == 0.0 || live.kick(50, 50, 170, 130, 0.0, v));
            let mut steps = Vec::new();
            for _ in 0..120 {
                live.tick(DT, Input::default()).unwrap();
                steps.push(live.substeps);
                if wait {
                    live.wait().unwrap();
                }
            }
            let (n, top) = sound(&live, "slow");
            eprintln!("{v} m/s, waited {wait}: {n} parts, top {top:.2} m/s, substeps {:?}", &steps[..12]);
            assert!(top < 20.0, "still flying at {top} m/s");
            assert!(n == 6_000 || !all && n < 6_000, "{n} of 6000 left");
        }
    }
}

/// What a splash loses was thrown over a wall: at the last tick it was seen it was outside the walls and about to cross
/// the world's side edge or fall past its bottom. Nothing vanishes from inside the box.
#[test]
fn what_a_splash_loses_went_over_the_wall() {
    for v in [-4.0, -30.0] {
        let Some((mut live, water)) = sandbox(20_000, "water") else { return };
        thrown(&mut live, water, 0.0, v);
        let mut last = live.read_particles().unwrap();
        // Lost at a side edge or the bottom outside the walls; lost any other way; and how many more were as near an
        // edge as the lost ones and stayed, which is the most that a loss inside the box could hide behind.
        let (mut side, mut bottom, mut inside, mut stayed, mut bad) = (0, 0, 0, 0, 0);
        let right = (2 * WALL + SANDBOX_W) as f32;
        for t in 0..240 {
            live.tick(DT, Input::default()).unwrap();
            live.wait().unwrap();
            let parts = live.read_particles().unwrap();
            let (mut at_side, mut at_bottom) = (0, 0);
            for [x, y, vx, vy] in &last {
                let (i, j) = ((x + vx * DT) / S, (y + (vy - 9.81 * DT) * DT) / S);
                if i < -EDGE[0] + 0.5 || i > right + EDGE[1] - 0.5 {
                    at_side += 1;
                } else if (x / S < 0.0 || x / S > right) && j < 0.5 {
                    at_bottom += 1;
                }
            }
            let gone = last.len().saturating_sub(parts.len());
            let (a, b) = (gone.min(at_side), gone.saturating_sub(at_side).min(at_bottom));
            if gone > a + b {
                eprintln!("tick {t}: {gone} gone, {at_side} at a side, {at_bottom} at the bottom");
                for [x, y, vx, vy] in last.iter().filter(|[x, ..]| x / S < 1.0 || x / S > right - 1.0) {
                    eprintln!("   {:.1},{:.1} v {vx:.1},{vy:.1}", x / S, y / S);
                }
            }
            (side, bottom, inside) = (side + a, bottom + b, inside + gone - a - b);
            stayed += (at_side + at_bottom).saturating_sub(gone);
            bad += parts.iter().flatten().filter(|n| !n.is_finite()).count();
            last = parts;
        }
        eprintln!(
            "{v} m/s: {} of 6000 left; over a wall and off a side {side}, over a wall and off the bottom {bottom}, inside {inside}, not finite {bad}, near an edge and stayed {stayed}, store {}, spread out of the plane {}",
            last.len(),
            live.matter.capacity(),
            live.depth_outflow(water)
        );
        assert_eq!((inside, bad, side + bottom + last.len()), (0, 0, 6_000));
    }
}

/// How far the world goes past the left and right walls' outer faces, px: 8 px of grid each side, less the 1.5 cells on the
/// left and 2.5 on the right that `out` in pour.wgsl keeps clear.
const EDGE: [f32; 2] = [5.0, 3.0];

/// Left alone for two minutes of its own time, water, sand and the two side by side keep their mass, stop and stay
/// finite. Sand goes on drinking, so its water is counted by mass and not by particles.
/// Slow, so not in every run: `cargo test --release -p jp-harness --test gpu_edges -- --ignored`.
#[test]
#[ignore]
fn matter_left_alone_keeps_its_mass() {
    let ids = jp_harness::run::new_sim(SceneId::Sandbox, S).unwrap().0;
    let sand = ids.table.id("sand").unwrap().0;
    for what in ["water", "sand", "both"] {
        let Some((mut live, water)) = sandbox(30_000, "water") else { return };
        if what != "water" {
            live.place(WALL + 10, WALL, WALL + 150, WALL + 60, sand);
        }
        if what != "sand" {
            live.place(WALL + 250, WALL, WALL + 390, WALL + 60, water);
        }
        let mut first = None;
        for t in 0..7_200u32 {
            live.tick(DT, Input::default()).unwrap();
            if t % 60 == 59 {
                live.wait().unwrap();
            }
            if t % 900 == 59 {
                let (n, top) = sound(&live, what);
                let mass = live.read_mass_px().unwrap();
                eprintln!("{what} {} s: {n} particles, mass {mass:.2} px, top {top:.2} m/s, out of the plane {}", (t + 1) / 60, live.depth_outflow(water) + live.depth_outflow(sand));
                let whole = *first.get_or_insert(mass);
                assert!((mass - whole).abs() <= 1e-4 * whole, "{what}: {whole} px became {mass}");
            }
        }
        assert!(sound(&live, what).1 < 1.0, "{what} still moves");
    }
}
