//! `cargo run --release -p jp-harness --features gpu --example inspect [filter ...]`: the viewer's `?flats=k` island on
//! the live GPU path at half its canvas, through scripted scenarios (`plan.rs`: pours, hose jets, push and draw strokes,
//! erases, rests), stepped in sim time so a busy machine changes nothing but the wall clock. A scenario past VMAX_STOP
//! stops there and keeps what it recorded. Into `public/inspect/<scenario>/`:
//!
//! - each second: `look-<s>.png` (the 3D look), `cards-<s>.png` (the flats as cards) and `flat<f>-<s>.png` per flat,
//!   four maps of its grid side by side: material, speed with the mean velocity of each 8 px block as an arrow,
//!   particles a pixel, and sleep (blue asleep, grey awake and still, orange awake and moving);
//! - `series.csv`: every quarter second, per flat and material: count, centre of mass, speeds, kinetic energy per
//!   particle, share asleep, top, and particles outside their flat's box;
//! - `tops.csv`: every quarter second, per flat and column, the top of the soil, of other grains and of liquids, in rows above
//!   the flat's floor;
//! - `run.csv`: every quarter second: particles, substeps, vmax, asleep regions;
//! - `cross.csv` (and `target/inspect/<scenario>/units.csv`): the crossing every tick, with more than one flat
//!   (`depth.rs`).
//!
//! - `target/inspect/<scenario>/parts-<s>.bin` each second: every particle as eight f32s, x, y, vx, vy (SI), material,
//!   asleep, enthalpy J/kg from 20 C, mass units boiled away, for `tools/inspect-analyse.py` and anything else.
//!
//! The index of scenarios goes to `public/inspect/scenarios.json` for the report page.
//!
//! For diagnosis: `VMAX_STOP=<m/s>` moves the stop, and `TRACE=<m/s>` writes `trace.csv`, every tick: particles,
//! made so far, substeps, vmax and, past that speed, the ten fastest particles where they are. `SOLVER=1` prints, at
//! each series sample, the pressure solve's CG breakdowns so far, b1's and b2's, and its largest alpha and beta
//! (`cg.wgsl` `roll`, bug 28). `LEDGER=<from s>[:<to s>][,...]` runs the ticks in those windows through the energy ledger
//! (`jp_gpu::Ledger`, review 2026-11-04 S1): each phase of each substep, its energy change, to `ledger.csv`, and a
//! line a tick of the phases summed over its substeps to stderr; `LEDGER_COLOURS=1` measures every friction colour.

mod acts;
mod depth;
mod draw;
mod plan;

use jp_gpu::Live;
use jp_harness::flats;
use jp_harness::run::new_sim;
use jp_harness::scenes::{self, SANDBOX_H, SANDBOX_W, SceneId, WALL};
use jp_materials::Family;
use plan::Scenario;
use std::fmt::Write as _;
use std::path::Path;

/// Half the viewer's canvas.
const CANVAS: (u32, u32) = (612, 336);
const VMAX_STOP: f32 = 60.0;
/// Series samples a second.
const SERIES_HZ: u32 = 4;

fn main() -> Result<(), String> {
    let filters: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new("public/inspect");
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut index = Vec::new();
    for sc in plan::all() {
        if !filters.is_empty() && !filters.iter().any(|f| sc.name.contains(f.as_str())) {
            continue;
        }
        let t0 = std::time::Instant::now();
        let r = run(&sc, &root.join(sc.name));
        match &r {
            Ok(note) => println!("{:<26} ok  {:6.1} s  {note}", sc.name, t0.elapsed().as_secs_f32()),
            Err(e) => println!("{:<26} ERR {e}", sc.name),
        }
        index.push((sc.name, r.unwrap_or_else(|e| e)));
    }
    // The index holds every scenario of the plan in its order, as the plan now has it: the note from this run, or
    // from the last that ran it.
    let old = std::fs::read_to_string(root.join("scenarios.json")).unwrap_or_default();
    let lines: Vec<String> = plan::all()
        .iter()
        .filter_map(|sc| {
            let tag = format!("{{\"name\":\"{}\",", sc.name);
            let note = index.iter().find(|(n, _)| *n == sc.name).map(|(_, r)| r.replace('"', "'")).or_else(|| {
                let l = old.lines().find(|l| l.starts_with(&tag))?;
                let at = l.find("\"note\":\"")? + 8;
                Some(l[at..].trim_end_matches(',').trim_end_matches("\"}").to_string())
            })?;
            Some(format!(
                "{{\"name\":\"{}\",\"title\":\"{}\",\"seconds\":{},\"flats\":{},\"cross\":{},\"settle\":{},\"acts_end\":{},\"note\":\"{note}\"}}",
                sc.name,
                sc.title,
                sc.seconds,
                sc.k,
                sc.cross,
                sc.settle,
                sc.acts_end()
            ))
        })
        .collect();
    std::fs::write(root.join("scenarios.json"), format!("[\n{}\n]\n", lines.join(",\n"))).map_err(|e| e.to_string())?;
    Ok(())
}

fn run(sc: &Scenario, dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // PIXEL_M=0.0075 is the viewer's high quality, 0.005 ultra.
    let px = std::env::var("PIXEL_M").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.015);
    let (mut sim, scene) = new_sim(SceneId::Sandbox, px)?;
    sim.settings.settle.enabled = sc.settle;
    let d = scenes::sandbox_density(px);
    let k = sc.k;
    let (start, view) = flats::island(k, d, &sim.table, &scene);
    sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, 400_000)?;
    let mut look = jp_harness::look::gpu_look(&sim, view);
    flats::look(&mut look, k, d, scene.view);
    live.show(&look);
    if let Some(e) = live.failed() {
        return Err(e);
    }
    let crossing = sc.cross && k > 1;
    live.set_crossing(crossing);
    live.set_depth_look(true);
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let pixel_m = sim.settings.pixel_size_m;
    let names: Vec<String> = (0..64u16).map(|m| sim.table.get(jp_materials::MaterialId(m)).map_or(String::new(), |x| x.name.clone())).collect();
    let geo = draw::Geo {
        k,
        d,
        w: ((SANDBOX_W + 2 * WALL) * d) as usize,
        h: (flats::STRIDE * d) as usize,
        box_h: (SANDBOX_H + 2 * WALL) * d,
        pixel_m,
        view_x0: view.x0,
        view_y0: view.y0,
    };
    let colours = draw::colours(&look, &sim.table);
    let grains: Vec<bool> = (0..64u16).map(|m| sim.table.get(jp_materials::MaterialId(m)).is_some_and(|x| x.family == Family::Granular)).collect();
    let liquids: Vec<bool> = (0..64u16).map(|m| sim.table.get(jp_materials::MaterialId(m)).is_some_and(|x| x.family == Family::Liquid)).collect();
    let soil = sim.table.id("soil").map_or(u16::MAX, |m| m.0);

    let mut series = String::from("t,flat,material,count,com_x_px,com_y_px,mean_v,p50_v,p99_v,max_v,ke,asleep,top_px,outside\n");
    let mut tops = String::from("t,flat,col,soil,grain,liquid\n");
    let mut depth = depth::Depth::new();
    let ctx = acts::Ctx { canvas: CANVAS, d, hz, look: &look };
    let mut stopped = None;
    let mut runlog = String::from("tick,t,particles,substeps,vmax,asleep_regions,rest_cells\n");
    let ticks = (sc.seconds * hz as f32).round() as u64;
    let vmax_stop = env_f32("VMAX_STOP").unwrap_or(VMAX_STOP);
    let trace_from = env_f32("TRACE");
    let solver = std::env::var("SOLVER").is_ok();
    let mut trace = String::from("tick,t,particles,spawned,substeps,vmax,rank,x_m,y_m,vx,vy,material\n");
    let mut worst = (0.0f32, 0u32, 0.0f32);
    let windows: Vec<(f32, f32)> = std::env::var("LEDGER")
        .map(|w| {
            w.split(',')
                .map(|w| {
                    let mut it = w.split(':').map(|x| x.parse::<f32>().unwrap_or(0.0));
                    let a = it.next().unwrap_or(0.0);
                    (a, it.next().unwrap_or(a))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut ledger = String::from("tick,t,substeps,substep,phase,de_j,note\n");
    // `HEAT=1` (pixel-game-4#106): the heat pass's tallies read every tick, and `heat.csv` a quarter second.
    let heat_log = std::env::var("HEAT").is_ok();
    let knock_heat = std::env::var("KNOCK").is_ok_and(|k| k.split(',').any(|x| x == "heat"));
    let mut hl = String::from(
        "t,particles,substeps,vmax,matter_j,vapour_held_j,air_j,out_j,boiled_steam_kg,clamp_hot_j,clamp_cold_j,box_j,t_max,lava_max,lava_mean,water_max\n",
    );
    let mut acc = [0.0f64; 4];
    let mass: Vec<f32> = (0..64u16).map(|m| sim.table.get(jp_materials::MaterialId(m)).map_or(0.0, |x| x.pixel_mass_kg(pixel_m))).collect();
    let lava_id = sim.table.id("lava").map_or(u16::MAX, |m| m.0);
    let water_id = sim.table.id("water").map_or(u16::MAX, |m| m.0);
    for tick in 0..=ticks {
        if tick > 0 {
            let t = (tick - 1) as f32 / hz as f32;
            let inp = acts::apply(&sc.acts, t, tick - 1, &mut sim, &mut live, &ctx)?;
            let measured = windows.iter().any(|&(a, b)| t >= a && t <= b);
            if measured {
                live.matter.ledger = Some(jp_gpu::Ledger::new(std::env::var("LEDGER_COLOURS").is_ok()));
            }
            // `KNOCK=heat` (pixel-game-4#161, #162 H3): the heat pass off, so no conduction, boiling, vapour or
            // thermal expansion; what is left of a symptom is mechanical.
            if knock_heat {
                live.matter.knock_heat();
            }
            live.tick(dt, inp)?;
            if let Some(l) = live.matter.ledger.take() {
                ledger_tick(&mut ledger, &l, tick, t, live.substeps);
            }
            if live.vmax > worst.0 {
                worst.0 = live.vmax;
            }
            worst.1 = worst.1.max(live.substeps);
            if heat_log {
                live.matter.collect_heat()?;
                let c = live.matter.heat_clamp_j();
                acc[0] += live.matter.heat_to_air_j();
                acc[1] += live.matter.boiled_kg()[1];
                acc[2] += c[0];
                acc[3] += c[1];
            }
            if crossing {
                depth.record(&live, tick, tick as f32 / hz as f32)?;
            }
            if let Some(from) = trace_from {
                trace_tick(&mut trace, &mut live, tick, hz, from)?;
            }
            if !live.vmax.is_finite() || live.vmax > vmax_stop {
                stopped = Some(format!("STOPPED: vmax {} at {:.2} s", live.vmax, tick as f32 / hz as f32));
                break;
            }
        }
        let series_due = tick % u64::from(hz / SERIES_HZ) == 0;
        let frame_due = tick % u64::from(hz) == 0;
        let sleep = if series_due || frame_due { Some(live.matter.sleep_reading()?) } else { None };
        if let Some(s) = &sleep {
            let _ = writeln!(runlog, "{tick},{:.4},{},{},{:.3},{},{}", tick as f32 / hz as f32, live.particles(), live.substeps, live.vmax, s.regions, s.cells);
        }
        if !(series_due || frame_due) {
            continue;
        }
        live.wait()?;
        if heat_log && series_due {
            let parts = live.read_particles_of()?;
            let heat = live.read_heat()?;
            let air = live.matter.air()?;
            let (mut hj, mut vj, mut tmax, mut lmax, mut lsum, mut ln, mut wmax) = (0.0f64, 0.0f64, f32::MIN, f32::MIN, 0.0f64, 0u32, f32::MIN);
            for (i, (_, m)) in parts.iter().enumerate() {
                let Some(&(h, _)) = heat.get(i) else { continue };
                let Some(row) = sim.table.get(jp_materials::MaterialId(*m)) else { continue };
                let kg = f64::from(mass.get(usize::from(*m)).copied().unwrap_or(0.0));
                hj += kg * f64::from(h);
                let t = row.temperature_at(h);
                if let Some(b) = row.boil_c.filter(|_| row.vapour_latent_j_kg > 0.0) {
                    let ph = &row.phase;
                    let raw = ph.melt_c + (h - h.clamp(ph.h_lo, ph.h_hi)) / row.specific_heat_j_kg_k;
                    vj += kg * f64::from(((raw - b) * row.specific_heat_j_kg_k).max(0.0));
                }
                tmax = tmax.max(t);
                if *m == lava_id {
                    lmax = lmax.max(t);
                    lsum += f64::from(t);
                    ln += 1;
                }
                if *m == water_id {
                    wmax = wmax.max(t);
                }
            }
            let t = tick as f32 / hz as f32;
            let _ = writeln!(
                hl,
                "{t:.2},{},{},{:.3},{hj:.1},{vj:.1},{:.1},{:.1},{:.6},{:.1},{:.1},{:.1},{tmax:.1},{lmax:.1},{:.1},{wmax:.1}",
                live.particles(),
                live.substeps,
                live.vmax,
                air.heat_j,
                acc[0],
                acc[1],
                acc[2],
                acc[3],
                hj + acc[0] + acc[2] + acc[3],
                lsum / f64::from(ln.max(1))
            );
        }
        if solver {
            let sc = live.matter.solver_scalars()?;
            eprintln!("tick {tick} vmax {:.1} breakdowns {} b2 {} max|alpha| {:.3e} max|beta| {:.3e}", live.vmax, sc[4], sc[7], sc[5], sc[6]);
        }
        let parts = live.read_particles_of()?;
        let asleep = live.read_asleep()?;
        let t = tick as f32 / hz as f32;
        let stats = draw::stats(&geo, k, &parts, &asleep);
        for ((f, m), s) in &stats {
            let n = s.count as f64;
            let name = names.get(usize::from(*m)).map_or("?", String::as_str);
            let _ = writeln!(
                series,
                "{t:.2},{f},{name},{},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{:.5},{:.4},{:.1},{}",
                s.count,
                s.sx / n,
                s.sy / n,
                s.sv / n,
                s.p50,
                s.p99,
                s.vmax,
                s.ke / n,
                s.asleep as f64 / n,
                s.top,
                s.outside
            );
        }
        for f in 0..k {
            for (c, col) in draw::tops(&geo, f, &parts, &grains, &liquids, soil).iter().enumerate() {
                if col.iter().any(|v| *v >= 0) {
                    let _ = writeln!(tops, "{t:.2},{f},{c},{},{},{}", col[0], col[1], col[2]);
                }
            }
        }
        // `PARTS_HZ=4` (pixel-game-4#161): the particle dumps at every series sample, `parts-q<quarter>.bin`.
        let quarter = std::env::var("PARTS_HZ").is_ok();
        if !frame_due && !quarter {
            continue;
        }
        let s = tick / u64::from(hz);
        // The particles as they stand, for analysis outside: x, y, vx, vy in SI, material, asleep, enthalpy, boiled; f32 each.
        let heat = live.read_heat()?;
        let raw = Path::new("target/inspect").join(sc.name);
        std::fs::create_dir_all(&raw).map_err(|e| e.to_string())?;
        let bytes: Vec<u8> = parts
            .iter()
            .enumerate()
            .flat_map(|(i, (p, m))| {
                let (h, w) = heat.get(i).copied().unwrap_or((0.0, 0));
                [p[0], p[1], p[2], p[3], f32::from(*m), f32::from(u8::from(asleep.get(i).copied().unwrap_or(false))), h, w as f32]
            })
            .flat_map(f32::to_le_bytes)
            .collect();
        let file = if quarter { format!("parts-q{}.bin", tick / u64::from(hz / SERIES_HZ)) } else { format!("parts-{s}.bin") };
        std::fs::write(raw.join(file), bytes).map_err(|e| e.to_string())?;
        if !frame_due {
            continue;
        }
        for f in 0..k {
            let img = draw::panels(&geo, f, &parts, &asleep, &colours, &look);
            jp_harness::media::png(&dir.join(format!("flat{f}-{s}.png")), &img, 1)?;
        }
        live.set_depth_look(false);
        live.set_hiding(false);
        let (cw, ch, cards) = live.capture()?;
        live.set_depth_look(true);
        live.set_hiding(true);
        let (lw, lh, rgba) = live.capture()?;
        jp_harness::media::png(&dir.join(format!("look-{s}.png")), &draw::image(lw, lh, rgba), 1)?;
        jp_harness::media::png(&dir.join(format!("cards-{s}.png")), &draw::image(cw, ch, cards), 1)?;
    }
    if heat_log {
        std::fs::write(dir.join("heat.csv"), &hl).map_err(|e| e.to_string())?;
    }
    if trace_from.is_some() {
        std::fs::write(dir.join("trace.csv"), &trace).map_err(|e| e.to_string())?;
    }
    if !windows.is_empty() {
        std::fs::write(dir.join("ledger.csv"), &ledger).map_err(|e| e.to_string())?;
    }
    for (name, body) in [("series.csv", &series), ("tops.csv", &tops), ("run.csv", &runlog), ("cross.csv", &depth.cross)] {
        std::fs::write(dir.join(name), body).map_err(|e| e.to_string())?;
    }
    // The units are large and for analysis only: with the particle dumps.
    let raw = Path::new("target/inspect").join(sc.name);
    std::fs::create_dir_all(&raw).map_err(|e| e.to_string())?;
    std::fs::write(raw.join("units.csv"), &depth.units).map_err(|e| e.to_string())?;
    let note = format!("vmax {:.2} m/s, substeps up to {}, {} particles at the end", worst.0, worst.1, live.particles());
    Ok(stopped.map_or(note.clone(), |s| format!("{s}; {note}")))
}

fn env_f32(key: &str) -> Option<f32> {
    std::env::var(key).ok().and_then(|v| v.parse().ok())
}

/// A tick of `trace.csv`: the run's numbers, and past `from` m/s the ten fastest particles.
fn trace_tick(out: &mut String, live: &mut Live, tick: u64, hz: u32, from: f32) -> Result<(), String> {
    let t = tick as f32 / hz as f32;
    let head = format!("{tick},{t:.4},{},{},{},{:.3}", live.particles(), live.spawned(), live.substeps, live.vmax);
    if live.vmax < from {
        let _ = writeln!(out, "{head},,,,,,");
        return Ok(());
    }
    live.wait()?;
    let parts = live.read_particles_of()?;
    let mut fast: Vec<(f32, usize)> = parts.iter().enumerate().map(|(i, (p, _))| (p[2].hypot(p[3]), i)).collect();
    fast.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (rank, (_, i)) in fast.iter().take(10).enumerate() {
        let (p, m) = &parts[*i];
        let _ = writeln!(out, "{head},{rank},{:.4},{:.4},{:.3},{:.3},{m}", p[0], p[1], p[2], p[3]);
    }
    Ok(())
}

/// A tick of the ledger: every line to `ledger.csv`, and the phases summed over the substeps to stderr.
fn ledger_tick(out: &mut String, l: &jp_gpu::Ledger, tick: u64, t: f32, substeps: u32) {
    let mut sums: Vec<(&str, f64)> = Vec::new();
    for e in &l.lines {
        let _ = writeln!(out, "{tick},{t:.4},{substeps},{},{},{:.6e},\"{}\"", e.substep, e.phase, e.de_j, e.note);
        match sums.iter_mut().find(|s| s.0 == e.phase) {
            Some(s) => s.1 += e.de_j,
            None => sums.push((e.phase, e.de_j)),
        }
    }
    let line: Vec<String> = sums.iter().map(|(p, d)| format!("{p} {d:+.3e}")).collect();
    let fast = l.lines.iter().rev().find(|e| e.phase == "net").map_or("", |e| e.note.as_str());
    eprintln!("ledger tick {tick} t {t:.3} subs {substeps}: {}; {fast}", line.join(", "));
}
