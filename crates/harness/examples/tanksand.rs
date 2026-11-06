//! The main battle tank on sand on the GPU path (pixel-game-4#223), at the 15 cm pixel (x10): it stands on rock, drives
//! into a sand pit 3 m deep, stops in the middle of it, drives on and stops again. Reports the shoes' height against the
//! ground on rock and on sand at rest (the sinkage), the rut left in the sand behind it from the particles, the speed
//! it made on sand, and the cost of a tick.
//! `cargo run --release -p jp-harness --example tanksand -- [throttle]`; `TANK_TRACE=1` prints the 10 Hz record,
//! `TANK_SECS=n` stops at n s (90),
//! `TANK_AT=px` spawns the tank n pixels into the floor (30, on rock; 175 is the pit's middle, to park on sand).

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, MBT, PixelRect};

const S: f32 = 0.15;
const TOP: i32 = 30;
const PIT: (i32, i32) = (60, 340);

fn main() {
    let throttle: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0.5);
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, S, S).unwrap();
    // ADR 0105's two changes, each off with =0.
    sim.settings.matter.body_load = std::env::var("BODY_LOAD").map_or(true, |v| v != "0");
    sim.settings.matter.body_friction = std::env::var("BODY_FRICTION").map_or(true, |v| v != "0");
    if std::env::var("EARLY").is_ok_and(|v| v == "1") {
        sim.settings.matter.bearing_early = true;
    }
    if let Some(n) = std::env::var("ROUNDS").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.bearing_rounds = n;
    }
    let rock = sim.table.id("rock").unwrap();
    let sand = sim.table.id("sand").unwrap();
    let mut c = commands_at(&sc, 0);
    let fill =
        |x0: i32, y0: i32, x1: i32, y1: i32| Command::Fill { material: rock, rect: PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 } };
    c.push(fill(0, 0, 400, TOP - 20));
    c.push(fill(0, TOP - 20, PIT.0, TOP));
    c.push(fill(PIT.1, TOP - 20, 400, TOP));
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.place(WALL + PIT.0, WALL + TOP - 20, WALL + PIT.1, WALL + TOP, sand.0);
    let surface = (WALL + TOP) as f32 * S;
    let at: i32 = std::env::var("TANK_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
    let vid = sim.bodies.add_tank(&sim.table, &sim.settings, MBT, (WALL + at) as f32 * S, surface, 1.0).expect("tank");
    let v0 = sim.bodies.vehicles()[0].clone();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    // Phases: settle on rock, drive to the pit's middle, stand, drive on, stand.
    let (mid, far) = ((WALL + 175) as f32 * S, (WALL + 300) as f32 * S);
    let (mut phase, mut since) = (0, 0.0f32);
    let (mut on_rock, mut on_sand) = (f32::NAN, f32::NAN);
    let (mut v_sand, mut v_n) = (0.0f32, 0);
    let (mut couple_ms, mut tick_ms, mut ticks) = (0.0f64, 0.0f64, 0u32);
    let shoes = |sim: &jp_sim::Sim| -> f32 {
        let s: Vec<f32> = v0.stations.iter().filter_map(|&id| sim.bodies.get(id).map(|(_, p)| p.y_m)).collect();
        s.iter().sum::<f32>() / s.len().max(1) as f32 - surface
    };
    let centre = |sim: &jp_sim::Sim| sim.bodies.get(v0.hull).map_or(f32::NAN, |(b, p)| p.x_m + b.mask.w as f32 * 0.5 * S * p.cos);
    let secs: u32 = std::env::var("TANK_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(90);
    for t in 0..(secs * hz) {
        let time = t as f32 * dt;
        since += dt;
        let x = centre(&sim);
        let (want, next) = match phase {
            0 => (0.0, since >= 3.0),
            1 => (throttle, x >= mid),
            2 => (0.0, since >= 4.0),
            3 => (throttle, x >= far),
            _ => (0.0, since >= 2.0),
        };
        if phase == 0 && next {
            on_rock = shoes(&sim);
        }
        if phase == 2 && next {
            on_sand = shoes(&sim);
        }
        sim.bodies.steer(vid, want, 0.0);
        let a = std::time::Instant::now();
        coupling.tick(&mut sim, &mut live, dt);
        let b = std::time::Instant::now();
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        couple_ms += (b - a).as_secs_f64() * 1e3;
        tick_ms += a.elapsed().as_secs_f64() * 1e3;
        ticks += 1;
        let Some((_, p)) = sim.bodies.get(v0.hull) else { panic!("hull gone at {time:.2} s") };
        if (phase == 1 || phase == 3) && x > (WALL + PIT.0 + 40) as f32 * S && x < far {
            v_sand += p.vx_m_s;
            v_n += 1;
        }
        if std::env::var("TANK_TRACE").is_ok() && t % (hz / 10) == 0 {
            let v = &sim.bodies.vehicles()[0];
            let loose: f32 = v.loose_n.iter().map(|l| l.1).sum();
            println!(
                "{time:.1} ph {phase} x {x:.2} y {:.3} vx {:.2} vy {:.2} shoes {:+.3} rock_n {:.0} loose_n {loose:.0} t_n {:.0} vmax {:.1} belt {:.2} w {:.0}",
                p.y_m,
                p.vx_m_s,
                p.vy_m_s,
                shoes(&sim),
                v.rock_n,
                v.loose_t_n,
                live.vmax,
                v.belt_m_s,
                v.weight_n
            );
        }
        if next {
            phase += 1;
            since = 0.0;
            if phase == 5 {
                break;
            }
        }
    }
    // The rut: the sand's top per column from the particles, behind the tank against the pit's untouched end.
    let parts = live.read_particles().unwrap();
    let cols = (PIT.1 - PIT.0) as usize;
    let mut top = vec![0.0f32; cols];
    for q in &parts {
        let c = (q[0] / S) as i32 - WALL - PIT.0;
        if (0..cols as i32).contains(&c) && q[2].hypot(q[3]) < 0.5 {
            top[c as usize] = top[c as usize].max(q[1] + 0.5 * S);
        }
    }
    let mean = |a: usize, b: usize| top[a..b].iter().sum::<f32>() / (b - a) as f32;
    let tail = (centre(&sim) / S) as i32 - WALL - PIT.0 - 40;
    let driven = mean(50, (tail.max(60) as usize).min(cols));
    let fresh = mean(cols - 12, cols);
    println!(
        "= shoes at rest: on rock {on_rock:+.3} m, on sand {on_sand:+.3} m: sinkage {:.3} m; rut {:.3} m (sand top {driven:.3} behind, {fresh:.3} untouched); speed on sand {:.2} m/s at throttle {throttle}; tick {:.2} ms, coupling {:.3} ms, over {ticks}; reached phase {phase}",
        on_rock - on_sand,
        fresh - driven,
        v_sand / v_n.max(1) as f32,
        tick_ms / f64::from(ticks),
        couple_ms / f64::from(ticks)
    );
}
