//! The tank parked and then driven on sand on the GPU path (pixel-game-4#240, #258, ADR 0119), at the viewer's world
//! scale: the tank the viewer makes there (the toy one below x10, ADR 0107) on a sand bed as deep as the tankfield
//! pit's (16 px) over rock. Reports the shoes' sinkage under the untouched sand surface and the hull's speed at 10 Hz,
//! then a summary line.
//! `cargo run --release -p jp-harness --example tanksand_footing -- [throttle]`; `SCALE=k` the world at x k (2.5); `LOCK=0`
//! without the bearing lock and the grains' friction on the body (`FRICTION=0|1` that alone); `PARK=s` and `DRIVE=s` the phases' lengths (20, 10);
//! `STATIONS=1` the matter's push on each station every half second against its share of the weight. `PLATE=w,h` a
//! steel plate w x h px set on the sand in the tank's place, never driven: the bearing cases' body on this bed;
//! `ECCENTRIC=f,d` with it a steady downward push of f times its weight d px right of its middle. `SLIDE=v` the plate
//! launched along the bed at v m/s: how far it slides against Coulomb's v^2 / (2 g tan(phi)) for the sand (#313).

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, MBT, PixelRect, Sim};

/// The rock under the sand and the sand's top, px above the floor, as the tankfield pit (public/viewer/starts.js).
const ROCK: i32 = 18;
const TOP: i32 = 34;
/// The bed's ends, px: wide enough that the drive stays on sand.
const BED: (i32, i32) = (10, 390);
/// Where the tank is parked, px: its middle, a quarter of the way along the bed.
const AT: i32 = 100;

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() {
    let throttle: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0.5);
    let k: f32 = env("SCALE", 2.5);
    let px = 0.015 * k;
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, px, px).unwrap();
    let lock = env("LOCK", 1) == 1;
    sim.settings.matter.bearing_lock = lock;
    sim.settings.matter.body_friction = env("FRICTION", u8::from(lock)) == 1;
    let rock = sim.table.id("rock").unwrap();
    let sand = sim.table.id("sand").unwrap();
    let mut c = commands_at(&sc, 0);
    let rect = |x0: i32, y0: i32, x1: i32, y1: i32| PixelRect { x0: WALL + x0, y0: WALL + y0, x1: WALL + x1, y1: WALL + y1 };
    c.push(Command::Fill { material: rock, rect: rect(0, 0, 400, ROCK) });
    c.push(Command::Fill { material: rock, rect: rect(0, ROCK, BED.0, TOP) });
    c.push(Command::Fill { material: rock, rect: rect(BED.1, ROCK, 400, TOP) });
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let mut live = match Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 200_000) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("no GPU solver here: {e}");
            return;
        }
    };
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.place(WALL + BED.0, WALL + ROCK, WALL + BED.1, WALL + TOP, sand.0);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut coupling = Coupling::default();
    // The bed settles a second before the tank goes on it.
    for _ in 0..hz {
        coupling.tick(&mut sim, &mut live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
    }
    let toy = jp_play::toy_factor(jp_play::world_scale_of(sim.settings.play_pixel_m));
    let spec = MBT.at_scale(toy);
    let surface = sand_top(&live, px, (BED.1 - 40, BED.1 - 10));
    let plate: Option<(i32, i32)> = std::env::var("PLATE").ok().and_then(|v| {
        let (w, h) = v.split_once(',')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    if let Some((w, h)) = plate {
        plate_run(&mut sim, &mut live, &mut coupling, (w, h), surface, px);
        return;
    }
    let vid = sim.bodies.add_tank(&sim.table, &sim.settings, spec, (WALL + AT) as f32 * px, surface, 1.0).expect("tank");
    let v0 = sim.bodies.vehicles()[0].clone();
    // The track's bottom: the footprint's middle (#258), else the stations' frames (their shoes' bottoms).
    let shoes = |sim: &Sim| -> f32 {
        if let Some(m) = sim.bodies.footprint_at(vid) {
            return m[1];
        }
        let s: Vec<f32> = v0.stations.iter().filter_map(|&id| sim.bodies.get(id).map(|(_, p)| p.y_m)).collect();
        s.iter().sum::<f32>() / s.len().max(1) as f32
    };
    let hull = |sim: &Sim| sim.bodies.get(v0.hull).map_or((f32::NAN, f32::NAN), |(_, p)| (p.x_m, p.vx_m_s.hypot(p.vy_m_s)));
    let (park, drive): (f32, f32) = (env("PARK", 20.0), env("DRIVE", 10.0));
    println!(
        "# x{k} pixel {px} m, toy {toy}, tank {:.0} kg, lock {lock}, friction {}, throttle {throttle}, sand top {surface:.3} m",
        spec.mass_kg, sim.settings.matter.body_friction
    );
    if let (Some(m), Some(fp)) = (sim.bodies.matter_mass(v0.hull), sim.bodies.footprint_at(vid)) {
        println!("# the whole tank's centre {:+.3} m ahead of the footprint's middle, {:.3} m above it", m.2[0] - fp[0], m.2[1] - fp[1]);
    }
    println!("t_s\tphase\tsink_m\tspeed_m_s\tx_m\tvmax\tfeet\thold\tcells\tpush_w\ttract_w\tpitch_mrad\tvy_mm_s\ty_mm\tfall_mm\tby_v_mm\tby_late_mm");
    let (mut rows, mut t) = (Vec::new(), 0u32);
    let x0 = hull(&sim).0;
    // The whole tank's weight as the matter sees it, N: the scale for the push on the hull and the traction.
    let whole_n = sim.bodies.matter_mass(v0.hull).map_or(f32::NAN, |m| m.0 as f32 * sim.settings.gravity_m_s2);
    // The whole tank's centre's height, m, and its fall split into what the velocities carried and the coupling's late
    // moves (each push times how late it landed); the rest is the rigid solver moving positions.
    let centre = |sim: &Sim| -> (f32, f32) {
        let parts = sim.bodies.matter_parts(v0.hull).unwrap_or_default();
        let kg: f64 = parts.iter().map(|p| p.2.mass_kg).sum();
        let vy: f64 = parts.iter().map(|p| p.2.mass_kg * f64::from(sim.bodies.get(p.0).map_or(0.0, |(_, q)| q.vy_m_s))).sum();
        (sim.bodies.matter_mass(v0.hull).map_or(f32::NAN, |m| m.2[1]), (vy / kg) as f32)
    };
    let (cy0, mut by_v, mut by_late) = (centre(&sim).0, 0.0f32, 0.0f32);
    while (t as f32) * dt < park + drive {
        let time = t as f32 * dt;
        let driving = time >= park;
        sim.bodies.steer(vid, if driving { throttle } else { 0.0 }, 0.0);
        let last = live.frames();
        coupling.tick(&mut sim, &mut live, dt);
        by_late += coupling.applied.iter().filter(|a| a.1 == v0.hull).map(|a| a.3[1] * last.saturating_sub(a.0) as f32 * dt).sum::<f32>();
        by_v += centre(&sim).1 * dt;
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        t += 1;
        if t % (hz / 10) == 0 {
            let (x, v) = hull(&sim);
            let sink = surface - shoes(&sim);
            let (f, h, n) = live.matter.lock_reading().unwrap_or((0, 0, 0));
            let push = coupling.applied.iter().filter(|a| a.1 == v0.hull).map(|a| a.2[1]).next_back().unwrap_or(0.0);
            let tract = sim.bodies.vehicles().first().map_or(0.0, |v| v.loose_t_n);
            let (pitch, vy, y) = sim.bodies.get(v0.hull).map_or((f32::NAN, f32::NAN, f32::NAN), |(_, p)| (p.sin.atan2(p.cos), p.vy_m_s, p.y_m));
            println!(
                "{:.1}\t{}\t{sink:.4}\t{v:.4}\t{:.3}\t{:.2}\t{f}\t{h}\t{n}\t{:.3}\t{:+.3}\t{:+.2}\t{:+.2}\t{:.2}\t{:+.2}\t{:+.2}\t{:+.2}",
                t as f32 * dt,
                u8::from(driving),
                x - x0,
                live.vmax,
                push / whole_n,
                tract / whole_n,
                1000.0 * pitch,
                1000.0 * vy,
                1000.0 * y,
                1000.0 * (centre(&sim).0 - cy0),
                1000.0 * by_v,
                1000.0 * by_late
            );
            rows.push((t as f32 * dt, driving, sink, v, x));
        }
        if std::env::var("STATIONS").is_ok() && t % (hz / 2) == 0 {
            stations(&sim, &coupling, surface);
        }
    }
    summary(&rows, park, park + drive);
}

/// A steel plate `w` x `h` px on the sand where the tank would be, parked for the whole run: its bottom under the
/// surface and its speed at 10 Hz, and the parked summary.
fn plate_run(sim: &mut Sim, live: &mut Live, coupling: &mut Coupling, (w, h): (i32, i32), surface: f32, px: f32) {
    let steel = sim.table.id("steel").expect("steel");
    let y0 = (surface / px).round() as i32;
    let x0 = WALL + AT - w / 2;
    let rect = PixelRect { x0, y0, x1: x0 + w, y1: y0 + h };
    let slide: f32 = env("SLIDE", 0.0);
    let launch = jp_sim::Launch { vx_m_s: slide, ..Default::default() };
    let c = vec![Command::Body { material: steel, rect, launch }];
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default())).unwrap();
    let id = sim.bodies.iter().next().map(|(b, _)| b.id).expect("plate");
    let q = 7850.0 * sim.settings.gravity_m_s2 * h as f32 * px;
    let ecc: Option<(f32, f32)> = std::env::var("ECCENTRIC").ok().and_then(|v| {
        let (f, d) = v.split_once(',')?;
        Some((f.parse().ok()?, d.parse().ok()?))
    });
    // In the plate's frame (its mask's bottom-left corner), m, and the force, N.
    let ecc = ecc.map(|(f, d)| {
        let wt = sim.bodies.get(id).map_or(0.0, |(b, _)| b.mass.mass_kg as f32) * sim.settings.gravity_m_s2;
        println!("# eccentric push {:.0} N ({f} of the weight) {d} px right of the middle", f * wt);
        ([(0.5 * w as f32 + d) * px, h as f32 * px], [0.0, -f * wt])
    });
    println!("# plate {w} x {h} px steel, {:.1} kPa, bottom {:.3} m, sand top {surface:.3} m", q / 1000.0, y0 as f32 * px);
    println!("t_s\tphase\tsink_m\tspeed_m_s\tx_m\tvmax\tfeet\thold\tcells");
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let park: f32 = env("PARK", 20.0);
    let (mut rows, mut t) = (Vec::new(), 0u32);
    let start_x = sim.bodies.get(id).map_or(f32::NAN, |(_, p)| p.x_m);
    // The sand's Coulomb friction on the plate's base: tan(phi), the corner rows' law against a wall (friction.wgsl).
    let mu = sim.table.get(sim.table.id("sand").expect("sand")).map_or(f32::NAN, |m| (m.friction_angle_deg * jp_base::dmath::DEG).tan());
    let mut stopped: Option<(f32, f32)> = None;
    while (t as f32) * dt < park {
        if let Some((at, f)) = ecc {
            sim.bodies.add_force(id, at, f);
        }
        coupling.tick(sim, live, dt);
        live.tick(dt, Input::default()).unwrap();
        live.wait().unwrap();
        t += 1;
        if t % (hz / 10) == 0 {
            let Some((_, p)) = sim.bodies.get(id) else { break };
            let (sink, v) = (surface - p.y_m, p.vx_m_s.hypot(p.vy_m_s));
            let (f, hd, n) = live.matter.lock_reading().unwrap_or((0, 0, 0));
            println!("{:.1}\t0\t{sink:.4}\t{v:.4}\t{:.3}\t{:.2}\t{f}\t{hd}\t{n}\t{:+.2}", t as f32 * dt, p.x_m, live.vmax, 1000.0 * p.sin.atan2(p.cos));
            rows.push((t as f32 * dt, false, sink, v, p.x_m));
            if slide > 0.0 && stopped.is_none() && p.vx_m_s.abs() < 0.01 {
                stopped = Some((t as f32 * dt, p.x_m - start_x));
            }
        }
    }
    if slide > 0.0 {
        let coulomb = slide * slide / (2.0 * sim.settings.gravity_m_s2 * mu);
        let end = rows.last().map_or(f32::NAN, |r| r.4) - start_x;
        let (ts, d) = stopped.map_or((f32::NAN, end), |s| s);
        println!("= slide: v0 {slide} m/s, mu {mu:.3}, stopped at {ts:.1} s after {d:.3} m (at the end {end:.3} m), Coulomb {coulomb:.3} m, ratio {:.2}", d / coulomb);
    }
    summary(&rows, park, park);
}

/// The sand's top over columns `cols` (px from the floor's wall), m: the highest still particle's top, averaged.
fn sand_top(live: &Live, px: f32, cols: (i32, i32)) -> f32 {
    let parts = live.read_particles().unwrap();
    let n = (cols.1 - cols.0) as usize;
    let mut top = vec![0.0f32; n];
    for q in &parts {
        let c = (q[0] / px) as i32 - WALL - cols.0;
        if (0..n as i32).contains(&c) && q[2].hypot(q[3]) < 0.5 {
            top[c as usize] = top[c as usize].max(q[1] + 0.5 * px);
        }
    }
    top.iter().sum::<f32>() / n as f32
}

/// The matter's push on each station and the hull, as a share of a seventh of the slice's weight, and each station's
/// shoe under the surface, m.
fn stations(sim: &Sim, coupling: &Coupling, surface: f32) {
    let v = &sim.bodies.vehicles()[0];
    let per = v.weight_n as f32 / v.stations.len() as f32;
    let fy = |id: u32| coupling.applied.iter().rev().find(|a| a.1 == id).map_or(0.0, |a| a.2[1]);
    let row: Vec<String> =
        v.stations.iter().map(|&id| format!("{:+5.2} {:+6.3}", fy(id) / per, sim.bodies.get(id).map_or(f32::NAN, |(_, q)| q.y_m - surface))).collect();
    let (_, q) = sim.bodies.track_contacts(v.id);
    let q: Vec<String> = q.iter().map(|h| format!("{h:+.3}")).collect();
    println!("# st | {} | hull {:+5.2} | above the hull frame {}", row.join(" | "), fy(v.hull) / per, q.join(" "));
}

/// The parked tank's sinkage at the end of the park and its drift over the park's last five seconds; the driven
/// tank's mean sinkage and speed over the drive's last half.
fn summary(rows: &[(f32, bool, f32, f32, f32)], park: f32, end: f32) {
    let at = |t: f32| rows.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).copied();
    let mean = |a: f32, b: f32, f: fn(&(f32, bool, f32, f32, f32)) -> f32| {
        let s: Vec<f32> = rows.iter().filter(|r| r.0 > a && r.0 <= b).map(f).collect();
        s.iter().sum::<f32>() / s.len().max(1) as f32
    };
    let (Some(p5), Some(p)) = (at(park - 5.0), at(park)) else { return };
    let half = park + 0.5 * (end - park);
    let dist = rows.last().map_or(0.0, |r| r.4) - p.4;
    println!(
        "= parked: sink {:.4} m at {park:.0} s, {:.4} m over the last 5 s, speed {:.4} m/s; driving: sink {:.4} m, speed {:.3} m/s, {dist:.2} m",
        p.2,
        p.2 - p5.2,
        mean(park - 5.0, park, |r| r.3),
        mean(half, end, |r| r.2),
        mean(half, end, |r| r.3)
    );
}
