//! pixel-game-4#301, ADR 0120: the Loader's bucket on the GPU path keeps what it digs. At x10 its plates are a pixel
//! thick; the push puts a grain its floor overtakes out on the face it came in from, so raised from the tankfield's sand
//! pit (as `?start=tankfield` builds it) the bucket holds a load, counted from the GPU's own grains in its frame. The
//! sand's mass is the grains' and stays theirs: their count does not change.

#![cfg(feature = "gpu")]

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, PixelRect};

const S: f32 = 0.15;
/// The flat's top and the pit's ends, pixels from the box's inside (starts.js TANKFIELD).
const TOP: i32 = 34;
const PIT: (i32, i32) = (250, 330);
/// The boom's orders, degrees from level, and the bucket's on the boom (data/machines.toml): carried, dug in with the
/// floor along the ground, curled back to its stop.
const CARRY: f32 = 20.0;
const DIG: f32 = -30.0;
const LEVEL: f32 = 25.0;
const CROWD: f32 = 70.0;
/// The share of the bucket's box a raised load must fill (tools/scoop-check.mjs CARRIED).
const CARRIED: f32 = 1.0 / 3.0;

fn floor(x: i32) -> i32 {
    (TOP - ((x - PIT.0) as f32 * 0.25).round() as i32).max(TOP - 16)
}

#[test]
fn the_loaders_bucket_raises_sand_out_of_the_pit() {
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, S, S).unwrap();
    let rock = sim.table.id("rock").unwrap();
    let sand = sim.table.id("sand").unwrap();
    let mut c = commands_at(&sc, 0);
    let fill =
        |x0: i32, y0: i32, x1: i32, y1: i32| Command::Fill { material: rock, rect: PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 } };
    c.push(fill(0, 0, PIT.0, TOP));
    c.push(fill(PIT.1, 0, 400, TOP));
    for x in PIT.0..PIT.1 {
        c.push(fill(x, 0, x + 1, floor(x)));
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    for x in PIT.0..PIT.1 {
        live.place(WALL + x, WALL + floor(x), WALL + x + 1, WALL + TOP, sand.0);
    }
    let b = jp_play::toy_factor(jp_play::world_scale_of(sim.settings.play_pixel_m));
    let spec = jp_play::machines::machine("Loader").unwrap().at_scale(b);
    let vid = sim.bodies.add_machine(&sim.table, &sim.settings, &spec, (WALL + 232) as f32 * S, (WALL + TOP) as f32 * S, 1.0).unwrap();
    let v0 = sim.bodies.vehicles().iter().find(|v| v.id == vid).cloned().unwrap();
    let bucket = *v0.stations.last().unwrap();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let half = 2.2 / 2.0 / S;
    let mid = |sim: &jp_sim::Sim| -> f32 {
        let xs: Vec<f32> = v0.stations[..2].iter().filter_map(|&id| sim.bodies.get(id).map(|(bd, p)| p.x_m + 0.5 * bd.mask.w as f32 * S)).collect();
        xs.iter().sum::<f32>() / xs.len().max(1) as f32 / S - WALL as f32
    };
    // The grains in the bucket's box, in its own frame, and all the sand's.
    let count = |sim: &jp_sim::Sim, live: &mut Live| -> (usize, usize, usize) {
        let parts = live.read_particles_of().unwrap();
        let (bd, p) = sim.bodies.get(bucket).unwrap();
        let (w, h) = (bd.mask.w as f32 * S, bd.mask.h as f32 * S);
        let all: Vec<_> = parts.iter().filter(|(_, m)| *m == sand.0).collect();
        let inside = all
            .iter()
            .filter(|(q, _)| {
                let (dx, dy) = (q[0] - p.x_m, q[1] - p.y_m);
                let (u, v) = (dx * p.cos + dy * p.sin, -dx * p.sin + dy * p.cos);
                (0.0..w).contains(&u) && (0.0..h).contains(&v)
            })
            .count();
        (inside, all.len(), bd.mask.pixels() as usize)
    };
    let (mut phase, mut since, mut grains0) = (0, 0.0f32, None);
    for _ in 0..(40 * hz) {
        since += dt;
        let x = mid(&sim);
        let (thr, boom, tilt, next) = match phase {
            0 => (0.0, CARRY, 0.0, since >= 3.0),
            1 => (0.0, DIG, LEVEL, since >= 3.5),
            2 => (1.0, DIG, LEVEL, x > PIT.0 as f32 + half + 5.0 || since >= 10.0),
            3 => (0.0, DIG, CROWD, since >= 1.5),
            _ => (0.0, CARRY, CROWD, since >= 4.0),
        };
        sim.bodies.command(vid, jp_bodies::Intent { throttle: thr, lay_to: Some(boom.to_radians()), tilt_to: Some(tilt.to_radians()), ..Default::default() });
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        // The placed sand is on the GPU after the first tick.
        if grains0.is_none() {
            grains0 = Some(count(&sim, &mut live).1);
        }
        if next {
            phase += 1;
            since = 0.0;
            if phase == 5 {
                break;
            }
        }
    }
    let (inside, grains, steel) = count(&sim, &mut live);
    let (bd, _) = sim.bodies.get(bucket).unwrap();
    let room = (bd.mask.w * bd.mask.h) as usize - steel;
    let st = sim.bodies.machine(vid).unwrap();
    let boom = st.arm.unwrap().1.to_degrees();
    println!("raised: {inside} grains in the bucket's box of {room} open pixels, boom at {boom:.1} deg; sand {grains0:?} -> {grains} grains");
    assert_eq!(phase, 5, "the sequence did not finish");
    assert!(boom > CARRY - 5.0, "the boom did not come up: {boom}");
    assert!(inside as f32 >= CARRIED * room as f32, "{inside} grains of {room}");
    assert_eq!(Some(grains), grains0, "sand made or lost");
}
