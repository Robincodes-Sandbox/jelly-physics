//! ADR 0034 step 1: ground drawn, erased and liquid placed on the GPU path as the CPU's `Fill` and `Erase` do. A rock
//! block drawn into the sandbox's water takes out the water inside it, an erased square loses its matter, placed water
//! adds a particle a free pixel, and the GPU's picture of the edited world matches `jp_render::render` of the same
//! ground with the read-back particles.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::look::{gpu_look, ground_colours};
use jp_harness::twin;
use jp_render::render;
use jp_sim::{Command, PixelRect};
use jp_world::{Particles, Spawn};

fn read(live: &mut Live) -> Vec<[f32; 4]> {
    live.request_particles(0);
    loop {
        if let Some((_, p, _)) = live.take_particles() {
            return p;
        }
        std::thread::yield_now();
    }
}

fn inside(p: &[[f32; 4]], s: f32, r: PixelRect) -> usize {
    let px = |m: f32| (m / s).floor() as i32;
    p.iter().filter(|q| (r.x0..r.x1).contains(&px(q[0])) && (r.y0..r.y1).contains(&px(q[1]))).count()
}

#[test]
fn gpu_ground_edits_match_cpu() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (mut sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 200_000) else { return };
    live.show(&gpu_look(&sim, v));
    let s = sim.settings.pixel_size_m;
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let tick = |live: &mut Live| live.tick(dt, Input::default()).unwrap();
    let rock = sim.table.id("rock").unwrap();
    let water = sim.table.id("water").unwrap();

    // Water first, placed in a block above the floor: a particle a free pixel.
    let n0 = read(&mut live).len();
    let pool = PixelRect { x0: v.x0 + 40, y0: v.y0 + 10, x1: v.x0 + 200, y1: v.y0 + 70 };
    let free = (pool.y0..pool.y1).flat_map(|y| (pool.x0..pool.x1).map(move |x| (x, y))).filter(|&(x, y)| sim.world.pixel(x, y).material.0 == 0).count();
    live.place(pool.x0, pool.y0, pool.x1, pool.y1, 0);
    for _ in 0..(free / 4096 + 2) {
        tick(&mut live);
    }
    let n1 = read(&mut live).len();
    assert_eq!(n1 - n0, free, "placed {} of {free} free pixels", n1 - n0);

    // Rock drawn into the water: nothing is left inside it.
    let block = PixelRect { x0: v.x0 + 90, y0: v.y0 + 20, x1: v.x0 + 130, y1: v.y0 + 50 };
    sim.edit(&Command::Fill { material: rock, rect: block });
    let c = ground_colours(&sim, block.x0, block.y0, block.x1, block.y1);
    live.set_ground(block.x0, block.y0, (block.x1 - block.x0) as usize, (block.y1 - block.y0) as usize, &c);
    tick(&mut live);
    let p = read(&mut live);
    assert_eq!(inside(&p, s, block), 0, "water left inside the drawn rock");
    assert!(p.len() < n1, "the rock took no water out");

    // Erased: a square across the rock's edge loses its ground and its water.
    let hole = PixelRect { x0: block.x0 - 10, y0: block.y0 + 5, x1: block.x0 + 10, y1: block.y0 + 25 };
    let selected = inside(&p, s, hole);
    assert!(selected > 0);
    let survivors = p.len() - selected;
    sim.edit(&Command::Erase { rect: hole });
    let c = ground_colours(&sim, hole.x0, hole.y0, hole.x1, hole.y1);
    live.set_ground(hole.x0, hole.y0, 20, 20, &c);
    live.erase(hole.x0, hole.y0, hole.x1, hole.y1);
    tick(&mut live);
    let p = read(&mut live);
    // ADR 0175 selects before motion. Adjacent water can enter the rim this tick.
    assert_eq!(p.len(), survivors, "erase removed a different count from its selection");
    let core = PixelRect { x0: hole.x0 + 2, y0: hole.y0 + 2, x1: hole.x1 - 2, y1: hole.y1 - 2 };
    assert_eq!(inside(&p, s, core), 0, "matter left in the erased square's interior");

    // A round brush erased as its rows takes out a disc, not the disc's bounding square: the corners keep their water.
    let (cx, cy, r) = (v.x0 + 65, v.y0 + 35, 15);
    let p0 = read(&mut live);
    let corner = |q: &[f32; 4]| {
        let (dx, dy) = (q[0] / s - cx as f32, q[1] / s - cy as f32);
        dx.abs() < r as f32 && dy.abs() < r as f32 && dx.hypot(dy) > r as f32 + 1.5
    };
    let before = p0.iter().filter(|q| corner(q)).count();
    for y in cy - r..cy + r {
        let half = ((r * r - (y - cy) * (y - cy)) as f32).sqrt() as i32;
        live.erase(cx - half, y, cx + half, y + 1);
    }
    tick(&mut live);
    let p = read(&mut live);
    let disc = p.iter().filter(|q| (q[0] / s - cx as f32).hypot(q[1] / s - cy as f32) < r as f32 - 1.5).count();
    let after = p.iter().filter(|q| corner(q)).count();
    eprintln!("round erase: {disc} left in the disc, corners {before} then {after}");
    assert_eq!(disc, 0, "matter left in the erased disc");
    assert!(before > 50 && after * 2 > before, "the corners lost their water: {before} then {after}");

    // A few ticks on, the picture is the CPU renderer's of the same ground and particles.
    for _ in 0..20 {
        tick(&mut live);
    }
    let parts = read(&mut live);
    let (_, _, gpu) = live.capture().unwrap();
    let mass = sim.table.get(water).unwrap().pixel_mass_kg(s);
    sim.world.particles = Particles::default();
    for q in &parts {
        sim.world.particles.push(Spawn {
            x_m: q[0],
            y_m: q[1],
            vx_m_s: q[2],
            vy_m_s: q[3],
            mass_kg: mass,
            material: water,
            seed: 0,
            enthalpy_j_kg: 0.0,
            moisture: 0.0,
        });
    }
    let cpu = render(&sim.snapshot(), &sim.table, v).rgba;
    let bad = cpu.as_chunks::<4>().0.iter().zip(gpu.as_chunks::<4>().0).filter(|(a, b)| a[..3] != b[..3]).count();
    eprintln!("placed {free}, {} particles at the end, {bad} of {} pixels differ", parts.len(), v.w * v.h);
    assert!(bad * 2000 <= v.w * v.h, "{bad} pixels differ from the CPU renderer");
}

// The interactive wall brush displaces a load, even when the fill and wall
// were placed in one paused edit. Raw set_ground above still replaces it.
#[test]
fn sandbox_walls_displace_existing_and_queued_water() {
    let sandbox = twin::STARTS.iter().position(|&n| n == "sandbox").unwrap() as u32;
    let (sim, scene) = twin::start(sandbox, false).unwrap();
    let v = scene.view;
    let Ok(mut live) = Live::headless(v.w as u32, v.h as u32, &sim.world, &sim.table, &sim.settings, 200_000) else { return };
    live.show(&gpu_look(&sim, v));
    let dt = 1.0 / sim.settings.tick_hz as f32;
    let s = sim.settings.pixel_size_m;
    let (x, y) = (v.x0 + 80, v.y0 + 16);
    let initial = read(&mut live).len();
    live.place(x, y, x + 80, y + 40, 0);
    let total = initial + 80 * 40;
    for bottom in [y + 20, y + 8] {
        let wall = PixelRect { x0: x + 10, x1: x + 70, y0: bottom, y1: bottom + 5 };
        live.paused = true;
        live.paint_ground(wall.x0, wall.y0, 60, 5, &[Some([90; 3]); 300]);
        live.tick(dt, Input::default()).unwrap();
        live.paused = false;
        for _ in 0..3 {
            live.tick(dt, Input::default()).unwrap();
        }
        let water = read(&mut live);
        assert_eq!(water.len(), total);
        assert_eq!(inside(&water, s, wall), 0);
        assert!(water.iter().all(|q| q[2].hypot(q[3]) < 12.0));
    }
}
