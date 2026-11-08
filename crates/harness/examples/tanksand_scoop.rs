//! The Loader's bucket in the tankfield's sand pit on the GPU path, natively (pixel-game-4#301), at the 15 cm pixel
//! (x10): it stands on the rock flat facing a pit of sand whose floor ramps up its west end, as `?start=tankfield`
//! builds it. It lowers the boom, drives in, curls the bucket back, raises the boom, backs out onto the flat and on 3 m, and tips the bucket.
//! At 10 Hz: the grains inside the bucket (in its own frame, between its back, floor and lip) and their mass, the boom's
//! and the bucket's joint torques, and the bucket's pose. `SCOOP_MASK=1` prints the bucket's pixels.
//! `cargo run --release -p jp-harness --example tanksand_scoop`.

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, PixelRect};

const S: f32 = 0.15;
/// The flat's top and the pit's ends, pixels from the box's inside (starts.js TANKFIELD, its row 34 and x 250..330).
const TOP: i32 = 34;
const PIT: (i32, i32) = (250, 330);
/// The boom's orders, degrees from level, and the bucket's: curled back to carry, tipped to dump.
const DIG: f32 = -30.0;
const CARRY: f32 = 20.0;
/// The boom backing out and on: low, so a nod onto the bucket is caught by the ground (pixel-game-4#308).
const TRAVEL: f32 = -10.0;
const CURL: f32 = 0.0;
/// The bucket's floor along the ground with the boom at DIG, degrees on the boom (data/machines.toml).
const LEVEL: f32 = 25.0;

/// The pit's rock floor, row by column (starts.js PIT_FLOOR).
fn floor(x: i32) -> i32 {
    (TOP - ((x - PIT.0) as f32 * 0.25).round() as i32).max(TOP - 16)
}

fn main() -> Result<(), String> {
    let arg = |i: usize, d: f32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    // The tip to dump at and the crowd to carry at, degrees of the bucket on the boom.
    let (tip, crowd) = (arg(1, -90.0), arg(2, 70.0));
    // The boom's dig and the bucket's on it, its floor along the ground.
    let (dig, level) = (arg(3, DIG), arg(4, LEVEL));
    // The throttle backing out, of full.
    let back = arg(5, 0.5);
    // The boom backing out and on, degrees: the travel height.
    let travel = arg(6, TRAVEL);
    // The bucket on the boom raised to dump: eased from its stop, so the cup doesn't stand upright and spill back.
    let high = arg(7, 45.0);
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, S, S)?;
    let rock = sim.table.id("rock").ok_or("no rock")?;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let grain_kg = sim.table.get(sand).map_or(0.0, |m| m.density_kg_m3) * S * S * S;
    let mut c = commands_at(&sc, 0);
    let fill =
        |x0: i32, y0: i32, x1: i32, y1: i32| Command::Fill { material: rock, rect: PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 } };
    c.push(fill(0, 0, PIT.0, TOP));
    c.push(fill(PIT.1, 0, 400, TOP));
    for x in PIT.0..PIT.1 {
        c.push(fill(x, 0, x + 1, floor(x)));
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000)?;
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    for x in PIT.0..PIT.1 {
        live.place(WALL + x, WALL + floor(x), WALL + x + 1, WALL + TOP, sand.0);
    }
    let b = jp_play::toy_factor(jp_play::world_scale_of(sim.settings.play_pixel_m));
    let spec = jp_play::machines::machine("Loader")?.at_scale(b);
    let vid = sim.bodies.add_machine(&sim.table, &sim.settings, &spec, (WALL + 232) as f32 * S, (WALL + TOP) as f32 * S, 1.0)?;
    let v0 = sim.bodies.vehicles().iter().find(|v| v.id == vid).cloned().ok_or("no Loader")?;
    let bucket = *v0.stations.last().ok_or("no bucket")?;
    if std::env::var("SCOOP_MASK").is_ok()
        && let Some((bd, _)) = sim.bodies.get(bucket)
    {
        for y in (0..bd.mask.h).rev() {
            let row: String = (0..bd.mask.w).map(|x| if bd.mask.material[(y * bd.mask.w + x) as usize] != 0 { '#' } else { '.' }).collect();
            println!("{row}");
        }
    }
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    let half = 2.2 / 2.0 / S;
    let mid = |sim: &jp_sim::Sim| -> f32 {
        let xs: Vec<f32> = v0.stations[..2].iter().filter_map(|&id| sim.bodies.get(id).map(|(bd, p)| p.x_m + 0.5 * bd.mask.w as f32 * S)).collect();
        xs.iter().sum::<f32>() / xs.len().max(1) as f32 / S - WALL as f32
    };
    let (mut phase, mut since, mut back_from) = (0, 0.0f32, 0.0f32);
    for t in 0..(80 * hz) {
        since += dt;
        let x = mid(&sim);
        // (throttle, boom, bucket, next)
        let (thr, boom, tilt, next) = match phase {
            0 => (0.0, CARRY, CURL, since >= 3.0),
            1 => (0.0, dig, level, since >= 3.5),
            2 => (1.0, dig, level, x > PIT.0 as f32 + half + 5.0 || since >= 10.0),
            3 => (0.0, dig, crowd, since >= 1.5),
            4 => (0.0, CARRY, crowd, since >= 4.0),
            5 => (-back, travel, crowd, x < PIT.0 as f32 - half - 3.0 || since >= 15.0),
            6 => (-back, travel, crowd, x < back_from - 20.0 || since >= 8.0),
            7 => (0.0, travel, crowd, since >= 1.5),
            8 => (0.0, CARRY, high, since >= 2.5),
            9 => (0.0, CARRY, tip, since >= 6.0),
            _ => (0.0, CARRY, tip, true),
        };
        sim.bodies.command(vid, jp_bodies::Intent { throttle: thr, lay_to: Some(boom.to_radians()), tilt_to: Some(tilt.to_radians()), ..Default::default() });
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default())?;
        live.wait()?;
        if t % (hz / 10) == 0 {
            let parts = live.read_particles_of()?;
            let Some((bd, p)) = sim.bodies.get(bucket) else { return Err("bucket gone".into()) };
            let (w, h) = (bd.mask.w as f32 * S, bd.mask.h as f32 * S);
            let (mut inside, mut near) = (0, 0);
            for (q, m) in &parts {
                if *m != sand.0 {
                    continue;
                }
                let (dx, dy) = (q[0] - p.x_m, q[1] - p.y_m);
                let (u, v) = (dx * p.cos + dy * p.sin, -dx * p.sin + dy * p.cos);
                if u >= 0.2 && u < w && v >= 0.15 && v < h - 0.15 {
                    inside += 1;
                }
                if u >= -0.3 && u < w + 0.3 && v >= -0.3 && v < h + 0.3 {
                    near += 1;
                }
            }
            // The bucket's box with the grains in it, a pixel a cell in its own frame: '#' its steel, digits grains.
            let snap =
                std::env::var("SCOOP_SNAP").ok().and_then(|v| v.split(',').map(|q| q.parse::<f32>().ok()).collect::<Option<Vec<_>>>()).unwrap_or_default();
            if snap.iter().any(|&q| (q - t as f32 * dt).abs() < 0.5 * dt * (hz / 10) as f32) {
                let (bw, bh) = (bd.mask.w + 4, bd.mask.h + 4);
                let mut n = vec![0u32; (bw * bh) as usize];
                for (q, m) in &parts {
                    if *m != sand.0 {
                        continue;
                    }
                    let (dx, dy) = (q[0] - p.x_m, q[1] - p.y_m);
                    let (u, v) = ((dx * p.cos + dy * p.sin) / S + 2.0, (-dx * p.sin + dy * p.cos) / S + 2.0);
                    if u >= 0.0 && v >= 0.0 && (u as i32) < bw && (v as i32) < bh {
                        n[(v as i32 * bw + u as i32) as usize] += 1;
                    }
                }
                println!("snap {:.1} s rot {:.1}", t as f32 * dt, p.sin.atan2(p.cos).to_degrees());
                for y in (0..bh).rev() {
                    let row: String = (0..bw)
                        .map(|x| {
                            let k = n[(y * bw + x) as usize];
                            let steel = bd.mask.at(x - 2, y - 2) != 0;
                            match (steel, k) {
                                (true, 0) => '#',
                                (true, _) => '@',
                                (false, 0) => '.',
                                (false, k) => char::from_digit(k.min(9), 10).unwrap_or('+'),
                            }
                        })
                        .collect();
                    println!("  {row}");
                }
            }
            let st = sim.bodies.machine(vid).ok_or("no machine")?;
            let pitch = sim.bodies.get(v0.hull).map_or(f32::NAN, |(_, h)| h.sin.atan2(h.cos).to_degrees());
            println!(
                "{:5.1} ph {phase} x {x:6.1} pitch {pitch:5.1} arm {:6.1} tilt {:6.1} bucket ({:6.1},{:6.1}) rot {:6.1} in {inside:3} ({:5.0} kg) near {near:4} boom {:7.0} N m weld {:6.0} N",
                t as f32 * dt,
                st.arm.map_or(f32::NAN, |a| a.1.to_degrees()),
                st.tilt.map_or(f32::NAN, |a| a.1.to_degrees()),
                p.x_m / S - WALL as f32,
                p.y_m / S - WALL as f32,
                p.sin.atan2(p.cos).to_degrees(),
                inside as f32 * grain_kg,
                st.arm_nm,
                st.weld_n.first().copied().unwrap_or(0.0),
            );
        }
        if next {
            phase += 1;
            since = 0.0;
            back_from = x;
            if phase == 11 {
                break;
            }
        }
    }
    Ok(())
}
