//! The plate load test (pixel-game-4#240): a rigid rock plate `B` pixels wide on a sand bed, loaded by a jack force
//! stepped through a list of bearing pressures, the sinkage recorded against time. The live GPU path with the CPU's
//! rigid step (the tank's coupling), or the CPU reference with `CPU=1`.
//!
//! `cargo run --release -p jp-harness --features gpu --example plate -- [out_dir]`
//!
//! Env: `SCALE=k` the pixel at k times 1.5 cm; `B` plate width px (40); `DEPTH` bed px (100); `T` plate px (4);
//! `STEPS` kPa list (10,25,50,75,100,125,150,175,200); `HOLD` s a step (3, times sqrt k); `SETTLE` s before the plate
//! (2); `SWEEPS` and `JAM=rate[,stress[,speed]]` as in `solid`; `MODEL=elastoplastic` (CPU); `PROBE=1`
//! writes the rows under the plate at each step's end (`rows-<kPa>.csv`); `PLATE` its material (rock); `MASS=1` loads by
//! the plate's own weight instead, as thick as the first step needs, one step (ADR 0105: the GPU never sees a wrench);
//! `EARLY=1` the kept friction impulses before the projection, `ROUNDS=n` extra projection-then-friction rounds a
//! substep (ADR 0105 fix 3); with `UNDER=1` only where a body bears, `REACH=r` and in the failure zones beside it, r
//! footprint widths out (`bearing_under_reach`); `LOCK=1` the bearing lock (`bearing_lock`). `TERRACE=h,e`: a terrace of sand h px over the bed from the left wall
//! to e px past the plate's right edge, which slumps to a slope while the bed settles, so the plate stands e px back
//! from a crest; the sand's top in 10 px columns is printed when the plate lands and at the end.
//! `BODY_LOAD=0` the old column, which a body's weight never reached; `BODY_FRICTION=0` no friction push on bodies.
//!
//! Writes `plate.csv` (10 Hz: t, q, sinkage, plate speed, tilt, the matter's push, vmax) and `steps.csv` (per step:
//! q, sinkage at the end, sink rate over the step's last half) to the out dir, and prints the steps.

use jp_gpu::{Input, Live};
use jp_harness::bodies::Coupling;
use jp_harness::run::commands_at;
use jp_harness::scenes::{SANDBOX_W, SceneId, WALL};
use jp_scene::start::new_sim_scaled;
use jp_sim::{Command, PixelRect, Sim};
use std::fmt::Write as _;

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// The sand's top over columns [x0, x1) px from the particles, m: each column's highest slow particle's top, meaned.
fn sand_top(parts: &[[f32; 4]], s: f32, x0: i32, x1: i32) -> f32 {
    let mut top = vec![f32::NAN; (x1 - x0).max(0) as usize];
    for q in parts {
        let c = (q[0] / s).floor() as i32 - x0;
        if (0..x1 - x0).contains(&c) && q[2].hypot(q[3]) < 0.5 {
            let t = &mut top[c as usize];
            *t = if t.is_nan() { q[1] + 0.5 * s } else { t.max(q[1] + 0.5 * s) };
        }
    }
    let v: Vec<f32> = top.into_iter().filter(|t| t.is_finite()).collect();
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// The rows under the plate as the last substep left them, per cell from the plate's bottom down its centre line and
/// along the row one cell under it: weight above W, projected pressure p, cell bound, cell row impulse as stress s, and
/// the grains' mean speed in the cell.
fn probe(live: &Live, s: f32, cx_px: f32, bottom_m: f32, parts: &[[f32; 4]]) -> Result<String, String> {
    let g = &live.matter;
    let (nx, ny) = g.cells;
    let (ox, oy) = g.origin_px;
    let [_, fr, acc, _] = g.friction_rows()?;
    let kinds = g.kinds()?;
    let phi = g.potential()?;
    let nc = (nx * ny) as usize;
    let h = 2.0 * s;
    let dt = acc[nc + ((nx + 1) * (ny + 1)) as usize];
    let rho = 1000.0f32;
    let mut speed = vec![(0.0f32, 0u32); nc];
    for q in parts {
        let (i, j) = (((q[0] / s).floor() as i32 - ox) / 2, ((q[1] / s).floor() as i32 - oy) / 2);
        if i >= 0 && j >= 0 && (i as u32) < nx && (j as u32) < ny {
            let e = &mut speed[(j as u32 * nx + i as u32) as usize];
            e.0 += q[2].hypot(q[3]);
            e.1 += 1;
        }
    }
    let ci = ((cx_px.floor() as i32 - ox) / 2).clamp(0, nx as i32 - 1) as u32;
    let jb = (((bottom_m / s).floor() as i32 - oy) / 2 - 1).clamp(0, ny as i32 - 1) as u32;
    let mut out = String::from("axis,i,j,depth_m,kind,w_pa,p_pa,bound_pa,s_pa,speed_m_s\n");
    let mut line = |axis: &str, i: u32, j: u32| {
        let c = (j * nx + i) as usize;
        let p = phi[c] * rho * h / dt.max(1e-9);
        let q = dt / h;
        let sp = if speed[c].1 > 0 { speed[c].0 / speed[c].1 as f32 } else { 0.0 };
        let _ = writeln!(
            out,
            "{axis},{i},{j},{:.4},{},{:.1},{:.1},{:.1},{:.1},{sp:.5}",
            bottom_m - (j as f32 + 0.5 + oy as f32 / 2.0) * h,
            kinds[c],
            fr[c],
            p,
            fr[2 * nc + c],
            acc[c] / q.max(1e-12)
        );
    };
    for j in (0..=jb).rev() {
        line("down", ci, j);
    }
    for i in 0..nx {
        line("across", i, jb);
    }
    Ok(out)
}

fn main() -> Result<(), String> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "target/plate".into());
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let k: f32 = env("SCALE", 1.0);
    let s = 0.015 * k;
    let (b, depth, mut t): (i32, i32, i32) = (env("B", 40), env("DEPTH", 100), env("T", 4));
    let steps: Vec<f32> =
        std::env::var("STEPS").unwrap_or_else(|_| "10,25,50,75,100,125,150,175,200".into()).split(',').filter_map(|x| x.parse().ok()).collect();
    let hold: f32 = env("HOLD", 3.0 * k.sqrt());
    let settle: f32 = env("SETTLE", 2.0 * k.sqrt());
    let cpu = std::env::var("CPU").is_ok();
    let (mut sim, sc) = new_sim_scaled(SceneId::Sandbox, s, s)?;
    if let Some(n) = std::env::var("SWEEPS").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.friction_iterations = n;
    }
    if let Ok(v) = std::env::var("JAM") {
        let mut it = v.split(',').filter_map(|x| x.parse::<f32>().ok());
        sim.settings.matter.jam_rate_hz = it.next().unwrap_or(0.0);
        if let Some(st) = it.next() {
            sim.settings.matter.jam_stress_pa = st;
        }
        if let Some(v) = it.next() {
            sim.settings.matter.jam_speed_m_s = v;
        }
    }
    if std::env::var("MODEL").is_ok_and(|m| m == "elastoplastic") {
        sim.settings.matter.granular_model = jp_materials::GranularModel::Elastoplastic;
    }
    if std::env::var("BODY_LOAD").is_ok_and(|v| v == "0") {
        sim.settings.matter.body_load = false;
    }
    if std::env::var("BODY_FRICTION").is_ok_and(|v| v == "0") {
        sim.settings.matter.body_friction = false;
    }
    if std::env::var("EARLY").is_ok_and(|v| v == "1") {
        sim.settings.matter.bearing_early = true;
    }
    if let Some(n) = std::env::var("ROUNDS").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.bearing_rounds = n;
    }
    if std::env::var("UNDER").is_ok_and(|v| v == "1") {
        sim.settings.matter.bearing_early_under = true;
    }
    if std::env::var("LOCK").is_ok_and(|v| v == "1") {
        sim.settings.matter.bearing_lock = true;
    }
    if let Some(r) = std::env::var("REACH").ok().and_then(|v| v.parse().ok()) {
        sim.settings.matter.bearing_under_reach = r;
    }
    let terrace: Option<(i32, i32)> = std::env::var("TERRACE").ok().and_then(|v| {
        let (h, e) = v.split_once(',')?;
        Some((h.parse().ok()?, e.parse().ok()?))
    });
    sim.settings.settle.enabled = false;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let plate_material = std::env::var("PLATE").unwrap_or_else(|_| "rock".into());
    let rock = sim.table.id(&plate_material).ok_or("no plate material")?;
    // MASS=1: the load is the plate's own weight, the plate as thick as the first step's pressure needs, no wrench.
    let by_mass = std::env::var("MASS").is_ok_and(|v| v == "1");
    if by_mass {
        let rho = sim.table.get(rock).ok_or("plate material")?.density_kg_m3;
        let q = steps.first().copied().unwrap_or(10.0);
        t = (q * 1e3 / (rho * sim.settings.gravity_m_s2 * s)).round().max(1.0) as i32;
    }
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let g = sim.settings.gravity_m_s2;
    let mut c = commands_at(&sc, 0);
    let bed = PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + depth };
    if cpu {
        c.push(Command::Fill { material: sand, rect: bed });
    }
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = if cpu {
        None
    } else {
        let mut l = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 400_000)?;
        l.show(&jp_harness::look::gpu_look(&sim, sc.view));
        l.place(bed.x0, bed.y0, bed.x1, bed.y1, sand.0);
        if let Some((h, e)) = terrace {
            l.place(bed.x0, bed.y1, WALL + SANDBOX_W / 2 + b / 2 + e, bed.y1 + h, sand.0);
        }
        Some(l)
    };
    let mut coupling = Coupling::default();
    let tick = |sim: &mut Sim, live: &mut Option<Live>, coupling: &mut Coupling| -> Result<(), String> {
        match live {
            Some(l) => {
                coupling.tick(sim, l, dt);
                l.tick(dt, Input::default())?;
                l.wait()
            }
            None => {
                sim.advance(&[]);
                Ok(())
            }
        }
    };
    let read = |sim: &Sim, live: &Option<Live>| -> Result<Vec<[f32; 4]>, String> {
        match live {
            Some(l) => l.read_particles(),
            None => Ok({
                let p = &sim.world.particles;
                (0..p.x_m.len()).map(|i| [p.x_m[i], p.y_m[i], p.vx_m_s[i], p.vy_m_s[i]]).collect()
            }),
        }
    };
    for _ in 0..(settle * hz as f32) as u32 {
        tick(&mut sim, &mut live, &mut coupling)?;
    }
    let cx = (WALL + SANDBOX_W / 2) as f32;
    let parts = read(&sim, &live)?;
    let surface = sand_top(&parts, s, cx as i32 - b, cx as i32 + b);
    let (px0, py0) = (cx as i32 - b / 2, (surface / s).ceil() as i32);
    let id = sim.bodies.next_id();
    let cmd = Command::Body { material: rock, rect: PixelRect { x0: px0, y0: py0, x1: px0 + b, y1: py0 + t }, launch: jp_sim::Launch::default() };
    if cpu {
        sim.advance(&[cmd]);
    } else {
        sim.advance_with(&[cmd], |_, _, _, _| Ok::<_, String>(Default::default()))?;
    }
    let mass = sim.bodies.get(id).ok_or("plate")?.0.mass.mass_kg as f32;
    let profile = |parts: &[[f32; 4]], when: &str| {
        let tops: Vec<String> = (0..SANDBOX_W / 10).map(|k| format!("{:.1}", sand_top(parts, s, WALL + 10 * k, WALL + 10 * k + 10) / s - WALL as f32)).collect();
        println!("sand top px per 10 px column from the left wall, {when}: {}", tops.join(" "));
    };
    if terrace.is_some() {
        profile(&parts, "as the plate lands");
    }
    let area = b as f32 * s * s;
    println!(
        "plate {b} x {t} px at {s} m: B {:.3} m, mass {mass:.3} kg, self {:.2} kPa; bed {depth} px, surface {surface:.4} m; {} substeps cap; path {}",
        b as f32 * s,
        mass * g / area / 1e3,
        sim.settings.matter.max_substeps,
        if cpu { "cpu" } else { "gpu" }
    );
    let bottom = |sim: &Sim| sim.bodies.get(id).map(|(_, p)| (p.y_m, p.vy_m_s, p.sin));
    let mut csv = String::from("t_s,q_kpa,sink_m,vy_m_s,tilt,push_kpa,vmax_m_s\n");
    let mut sum = String::from("q_kpa,sink_m,rate_m_s,tilt\n");
    let mut time = 0.0f32;
    let probe_on = std::env::var("PROBE").is_ok();
    for &q in &steps {
        let force = if by_mass { 0.0 } else { (q * 1e3 * area - mass * g).max(0.0) };
        let n = (hold * hz as f32) as u32;
        let mut mid = f32::NAN;
        let mut push = 0.0f32;
        for i in 0..n {
            sim.bodies.add_wrench(id, [0.0, -force], 0.0);
            tick(&mut sim, &mut live, &mut coupling)?;
            time += dt;
            if let Some(&(_, _, f, _)) = coupling.applied.iter().find(|a| a.1 == id) {
                push = 0.9 * push + 0.1 * f[1];
            }
            let Some((y, vy, tilt)) = bottom(&sim) else { return Err(format!("plate gone at {time:.2} s")) };
            if i == n / 2 {
                mid = y;
            }
            let vmax = live.as_ref().map_or(0.0, |l| l.vmax);
            if vmax > 30.0 || !y.is_finite() {
                return Err(format!("runaway at {time:.2} s: vmax {vmax}, y {y}"));
            }
            if i % (hz / 10).max(1) == 0 {
                let _ = writeln!(csv, "{time:.3},{q},{:.5},{vy:.5},{tilt:.5},{:.2},{vmax:.3}", surface - y, push / area / 1e3);
            }
        }
        let (y, _, tilt) = bottom(&sim).ok_or("plate gone")?;
        let rate = (mid - y) / (hold - hold * 0.5 - dt * 0.5).max(dt);
        println!(
            "q {q:6.1} kPa  sink {:+.4} m ({:+.2} px)  rate {rate:+.5} m/s  tilt {tilt:+.4}  push {:.1} kPa",
            surface - y,
            (surface - y) / s,
            push / area / 1e3
        );
        let _ = writeln!(sum, "{q},{:.5},{rate:.6},{tilt:.5}", surface - y);
        if probe_on && let Some(l) = &live {
            let parts = l.read_particles()?;
            std::fs::write(format!("{out}/rows-{q}.csv"), probe(l, s, cx, y, &parts)?).map_err(|e| e.to_string())?;
        }
        if surface - y > 0.8 * depth as f32 * s {
            println!("the plate is near the floor; stopping");
            break;
        }
    }
    if terrace.is_some() {
        profile(&read(&sim, &live)?, "at the end");
    }
    std::fs::write(format!("{out}/plate.csv"), csv).map_err(|e| e.to_string())?;
    std::fs::write(format!("{out}/steps.csv"), sum).map_err(|e| e.to_string())?;
    Ok(())
}
