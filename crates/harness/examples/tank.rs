//! The main battle tank on rock (pixel-game-4#223): the rigid side only, no GPU, at the 15 cm pixel (x10). Each
//! course is a rock ground drawn in pixels; the tank drives at full throttle from rest and the record is sampled at
//! 10 Hz. Usage: `cargo run --release -p jp-harness --example tank -- <course> [arg]`, with course one of
//!   flat           top speed and the 0 to 30 km/h time on 600 m of level rock
//!   grade <pct>    a run-up, then a ramp of that gradient 12 m high: does it reach the top
//!   step <m>       a vertical step of that height after a run-up
//!   ditch <m>      a ditch of that width, 2.5 m deep
//!   rest           standing on level rock and on a 30% slope, brakes on: the hull's speed sampled
//!   fire [deg]     standing on level rock, the gun laid to that elevation, fired at 0 s: the recoil's push and rock
//! then optionally `[throttle] [start offset m]` for the obstacle courses (default full throttle, no offset).
//! Prints `t x y vx vy pitch belt cap rock_n` rows and a summary line starting `=`; `TANK_TRACE=a,b` adds every tick
//! from a to b seconds with each contact of the tank's parts.

use jp_materials::{Settings, Table};
use jp_sim::MBT;
use jp_sim::{Command, PixelRect, Sim};

const S: f32 = 0.15;

fn fill(sim: &mut Sim, mat: &str, x0: i32, y0: i32, x1: i32, y1: i32) {
    let material = sim.table.id(mat).unwrap();
    sim.edit(&Command::Fill { material, rect: PixelRect { x0, y0, x1, y1 } });
}

/// Rock under a height profile, pixels: one rectangle per run of equal height.
fn ground(sim: &mut Sim, w: i32, h: impl Fn(i32) -> i32) {
    let mut x0 = 0;
    for x in 1..=w {
        if x == w || h(x) != h(x0) {
            fill(sim, "rock", x0, 0, x, h(x0));
            x0 = x;
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let course = args.get(1).map_or("flat", String::as_str);
    let arg: f32 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0.0);
    // Optional: the throttle the obstacle courses are driven at (a crawl, as the class's step and trench figures are
    // taken), and a start offset in metres, so repeated runs meet the pixels differently.
    let crawl: f32 = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(1.0);
    let offset: f32 = args.get(4).and_then(|a| a.parse().ok()).unwrap_or(0.0);
    let table = Table::builtin().unwrap();
    let mut settings = Settings::builtin().unwrap();
    settings.pixel_size_m = S;
    settings.play_pixel_m = S;
    let hz = settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut sim = Sim::new(table, settings, 0x5eed);
    let base = 20;
    let px = |m: f32| (m / S).round() as i32;
    // Where the hull's rear has to get to for the course to count as crossed, m (the hull frame is the tank's rear).
    let at = |p: i32| p as f32 * S;
    let (start_x, seconds, throttle, goal): (f32, f32, f32, f32) = match course {
        "flat" => {
            ground(&mut sim, px(600.0), |_| base);
            (10.0, 30.0, 1.0, f32::INFINITY)
        }
        "grade" => {
            let (x0, rise) = (px(25.0), px(12.0));
            let run = (rise as f32 * 100.0 / arg) as i32;
            ground(&mut sim, x0 + run + px(30.0), |x| base + ((x - x0).clamp(0, run) as f32 * arg / 100.0).round() as i32);
            (10.0, 90.0, 1.0, at(x0 + run) + 2.0)
        }
        "step" => {
            let x0 = px(30.0);
            ground(&mut sim, x0 + px(30.0), |x| base + if x >= x0 { px(arg) } else { 0 });
            (10.0, 60.0, 1.0, at(x0) + 2.0)
        }
        "ditch" => {
            let (x0, wd) = (px(30.0), px(arg));
            ground(&mut sim, x0 + wd + px(30.0), |x| if x >= x0 && x < x0 + wd { base - px(2.5) } else { base });
            (10.0, 60.0, 1.0, at(x0 + wd) + 2.0)
        }
        "fire" => {
            ground(&mut sim, px(60.0), |_| base);
            (12.0, 6.0, 0.0, f32::INFINITY)
        }
        "rest" => {
            ground(&mut sim, px(60.0), |x| base + if x > px(25.0) { ((x - px(25.0)) as f32 * 0.3).round() as i32 } else { 0 });
            (if arg > 0.0 { 40.0 } else { 12.0 }, 20.0, 0.0, f32::INFINITY)
        }
        _ => panic!("course flat | grade <pct> | step <m> | ditch <m> | rest [1 for the slope]"),
    };
    let ground_y = |x: f32, sim: &Sim| -> f32 {
        let xi = (x / S) as i32;
        (0..400).rev().find(|&y| sim.world.pixel(xi, y).material.0 != 0).map_or(0.0, |y| (y + 1) as f32 * S)
    };
    let start_x = start_x + offset;
    let throttle = if matches!(course, "step" | "ditch" | "grade") { throttle * crawl } else { throttle };
    let gy = ground_y(start_x, &sim);
    let vid = sim.bodies.add_tank(&sim.table, &sim.settings, MBT, start_x, gy, 1.0).expect("tank");
    let hull = sim.bodies.vehicles()[0].hull;
    println!(
        "# course {course} {arg} share {:.4} slice mass {:.0} kg",
        sim.bodies.vehicles()[0].share,
        sim.bodies
            .iter()
            .filter(|(b, _)| {
                let v = &sim.bodies.vehicles()[0];
                b.id == v.hull || v.stations.contains(&b.id) || v.gun == Some(b.id)
            })
            .map(|(b, _)| b.mass.mass_kg)
            .sum::<f64>()
    );
    let settle = 2.0;
    let (mut t30, mut vmax, mut xmax, mut ymax, mut crossed) = (None, 0.0f32, 0.0f32, f32::MIN, None);
    let (mut pitch_max, mut vy_max) = (0.0f32, 0.0f32);
    let mut rest_v = Vec::new();
    let (mut fired, mut pitch_at, mut x_at, mut vx_min, mut x_min, mut pitch_lo, mut pitch_hi) = (None, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (x_start, y_start) = {
        let (_, p) = sim.bodies.get(hull).unwrap();
        (p.x_m, p.y_m)
    };
    let wall = std::time::Instant::now();
    let n = ((seconds + settle) * hz as f32) as u32;
    for i in 0..n {
        let t = i as f32 * dt - settle;
        let lay = if course == "fire" && t < 0.0 {
            (arg.to_radians() - sim.bodies.vehicles()[0].elevation).signum()
                * f32::from(u8::from((arg.to_radians() - sim.bodies.vehicles()[0].elevation).abs() > 0.01))
        } else {
            0.0
        };
        sim.bodies.steer(vid, if t >= 0.0 { throttle } else { 0.0 }, lay);
        if course == "fire" && t >= 0.0 && fired.is_none() {
            let (_, p) = sim.bodies.get(hull).unwrap();
            (pitch_at, x_at) = (p.sin.atan2(p.cos).to_degrees(), p.x_m);
            fired = sim.bodies.fire(vid);
        }
        sim.bodies.step(&sim.world, &sim.table, &sim.settings, dt);
        let Some((_, p)) = sim.bodies.get(hull) else {
            println!("= hull gone at {t:.2} s");
            return;
        };
        let v = &sim.bodies.vehicles()[0];
        if t >= 0.0 {
            pitch_max = pitch_max.max(p.sin.atan2(p.cos).to_degrees().abs());
            vy_max = vy_max.max(p.vy_m_s.abs());
            if crossed.is_none() && p.x_m >= goal {
                crossed = Some(t);
            }
            vmax = vmax.max(p.vx_m_s);
            xmax = xmax.max(p.x_m - x_start);
            ymax = ymax.max(p.y_m - y_start);
            if t30.is_none() && p.vx_m_s >= 30.0 / 3.6 {
                t30 = Some(t);
            }
            if course == "fire" {
                let pitch = p.sin.atan2(p.cos).to_degrees() - pitch_at;
                (vx_min, x_min, pitch_lo, pitch_hi) = (vx_min.min(p.vx_m_s), x_min.min(p.x_m - x_at), pitch_lo.min(pitch), pitch_hi.max(pitch));
            }
            if course == "rest" && t >= 5.0 {
                rest_v.push(p.vx_m_s.hypot(p.vy_m_s));
            }
        }
        let trace =
            std::env::var("TANK_TRACE").ok().and_then(|w| w.split_once(',').map(|(a, b)| (a.parse::<f32>().unwrap_or(0.0), b.parse::<f32>().unwrap_or(0.0))));
        if i % (hz / 10) == 0 || trace.is_some_and(|(a, b)| t >= a && t < b) {
            println!(
                "{t:.1} {:.2} {:.3} {:.3} {:.3} {:.2} {:.2} {:.0} {:.0}",
                p.x_m,
                p.y_m,
                p.vx_m_s,
                p.vy_m_s,
                p.sin.atan2(p.cos).to_degrees(),
                v.belt_m_s,
                v.cap_n,
                v.rock_n
            );
            if trace.is_some_and(|(a, b)| t >= a && t < b) {
                let (cs, hs) = sim.bodies.track_contacts(vid);
                println!("#   heights {}", hs.iter().map(|h| format!("{h:.3}")).collect::<Vec<_>>().join(" "));
                for (id, ci, at, n, j) in cs.iter().filter(|c| c.4 > 0.0) {
                    println!("#   part {id} c{ci} at {:.3},{:.3} n {:.2},{:.2} j {:.1}", at[0], at[1], n[0], n[1], j);
                }
            }
        }
        if crossed.is_some_and(|c| t > c + 2.0) {
            break;
        }
    }
    let ms = wall.elapsed().as_secs_f64() * 1e3 / f64::from(n);
    match course {
        "flat" => println!("= top {vmax:.2} m/s ({:.1} km/h), 0-30 km/h {}, step {ms:.3} ms", vmax * 3.6, t30.map_or("never".into(), |t| format!("{t:.2} s"))),
        "fire" => {
            let (_, p) = sim.bodies.get(hull).unwrap();
            let (_, _, kg, v) = fired.unwrap_or_default();
            println!(
                "= fired {kg} kg at {v} m/s, elevation {:.1} deg: hull vx least {vx_min:.3} m/s (free recoil of the whole tank {:.3}), moved back {:.3} m, ends {:.3} m; pitch {pitch_lo:+.2} to {pitch_hi:+.2} deg; step {ms:.3} ms",
                sim.bodies.vehicles()[0].elevation.to_degrees(),
                -(kg * v) as f64 / MBT.mass_kg,
                -x_min,
                p.x_m - x_at
            );
        }
        "rest" => {
            rest_v.sort_by(f32::total_cmp);
            let med = rest_v[rest_v.len() / 2];
            println!("= rest speed median {med:.2e} max {:.2e} m/s over {} ticks", rest_v.last().unwrap(), rest_v.len());
        }
        _ => println!(
            "= {} went {xmax:.1} m forward, rose {ymax:.2} m, top {vmax:.2} m/s, pitch max {pitch_max:.1} deg, |vy| max {vy_max:.2} m/s, step {ms:.3} ms",
            crossed.map_or("STOPPED".into(), |t| format!("crossed at {t:.2} s,"))
        ),
    }
}
