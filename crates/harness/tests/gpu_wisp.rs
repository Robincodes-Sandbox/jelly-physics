//! The wisp (pixel-game-4#247): a body moving through liquid must never stack particles onto one point. A particle the
//! body overlaps goes to the nearest open pixel (bodies.wgsl `push`); if every particle from one body pixel lands on
//! the same point at the same velocity, they see the grid alike and move as one for ever, a point mass of many
//! particles that ploughs through the pool. A brick disc sinks through water and through molten glass, and no two
//! particles may then share a position.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_materials::MaterialId;
use jp_sim::{Command, PixelRect};
use std::collections::HashMap;

const PIXEL_M: f32 = 0.015;
const MID: i32 = WALL + SANDBOX_W / 2;

fn disc(a: i32) -> Vec<bool> {
    let d = 2 * a;
    (0..d * d).map(|k| ((k % d) as f32 + 0.5 - a as f32).hypot((k / d) as f32 + 0.5 - a as f32) < a as f32).collect()
}

/// Sinks a brick disc of radius 8 px from the top of a pool of `liquid` 160 px deep for `seconds`; returns the
/// particle count and how many share a bit-identical position with another, sampled every half second, worst kept.
fn sink(liquid: &str, seconds: f32) -> Option<(usize, usize)> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, PIXEL_M).unwrap();
    let l = sim.table.id(liquid).unwrap();
    let mut c = commands_at(&sc, 0);
    c.push(Command::Fill { material: l, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + 160 } });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 50_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return None;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let a = 8;
    let m: MaterialId = sim.table.id("brick").unwrap();
    sim.add_shape(m, MID - a, WALL + 150 - a, 2 * a, 2 * a, &disc(a)).unwrap();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let (mut n, mut worst) = (0, 0);
    let every = (hz / 2).max(1);
    for k in 0..(seconds * hz as f32) as u32 {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        if (k + 1) % every != 0 {
            continue;
        }
        live.request_particles(u64::from(k));
        live.wait().unwrap();
        let (_, parts, _) = live.take_particles().unwrap();
        let mut at: HashMap<(u32, u32), usize> = HashMap::new();
        for q in &parts {
            *at.entry((q[0].to_bits(), q[1].to_bits())).or_default() += 1;
        }
        let shared: usize = at.values().filter(|&&c| c > 1).sum();
        eprintln!("{liquid} t {:.1} s: {} particles, {shared} share a position", (k + 1) as f32 * dt, parts.len());
        n = parts.len();
        worst = worst.max(shared);
    }
    Some((n, worst))
}

#[test]
fn a_disc_sinking_through_water_stacks_no_particles() {
    let Some((n, shared)) = sink("water", 2.0) else { return };
    assert!(n > 0);
    assert_eq!(shared, 0, "{shared} of {n} particles share a position with another");
}

#[test]
fn a_disc_sinking_through_molten_glass_stacks_no_particles() {
    let Some((n, shared)) = sink("molten glass", 2.0) else { return };
    assert!(n > 0);
    assert_eq!(shared, 0, "{shared} of {n} particles share a position with another");
}
