//! `jp budget [workload ...]`: the GPU frame budget (ADR 0040, `data/budget.toml`, `docs/BUDGET.md`). Each reference
//! pour runs in the sandbox at the viewer's canvas on the live GPU path; at the end of each second one substep and
//! one picture are timed kernel by kernel with GPU timestamps, and a frame is the substeps a tick that second times
//! the substep, plus the picture. The worst second of each pour is set against the allocation of every phase, and of
//! the whole. Non-zero when anything is over on a quiet machine; on a busy one it is printed as not a verdict.
//! Every run is appended to `tests/history/budget.jsonl`.

use crate::compare::{BUSY_GPU_PCT, BUSY_LOAD, busy};
use jp_gpu::{Input, Live};
use jp_harness::flats;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::{self, SANDBOX_W, SceneId, WALL};
use jp_sim::{Command, PixelRect};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

#[derive(Deserialize)]
struct Budget {
    target: String,
    frame_ms: f64,
    gpu_ms: f64,
    dispatches: f64,
    canvas: [u32; 2],
    pixel_m: f32,
    phases: BTreeMap<String, f64>,
}

/// A reference pour: water `fill_px` deep, then each (material, seconds, x as a fraction of the canvas) in turn
/// through the 64 px nozzle, then `rest_s` of nothing. With `body`, a block of (material, width, height) px is dropped
/// mid-box from 40 px above the water at the start, coupled as the viewer couples it (ADR 0042). With `flats` over 1,
/// the world is the island in that many flats instead (ADR 0050, `?flats=k`), left `still_s` to fall asleep before
/// the pours, which aim at the front flat.
struct Workload {
    name: &'static str,
    fill_px: i32,
    pours: &'static [(&'static str, u32, f32)],
    rest_s: u32,
    body: Option<(&'static str, i32, i32)>,
    flats: u32,
    still_s: u32,
    /// The hose's pressure, Pa, aimed straight up for the pours, 0 for the plain spout; a workload with one runs only
    /// by name (`jp budget fountain`): the overhead band loaded (ADR 0078), not a reference pour.
    up_pa: f32,
    /// The hose's aim for the pours when `up_pa` is set, radians from straight down (the viewer's `aim`).
    aim_rad: f32,
}

const WORKLOADS: &[Workload] = &[
    Workload { name: "water", fill_px: 110, pours: &[("water", 3, 0.5)], rest_s: 2, body: None, flats: 1, still_s: 0, up_pa: 0.0, aim_rad: 0.0 },
    Workload { name: "sand", fill_px: 60, pours: &[("sand", 3, 0.5)], rest_s: 2, body: None, flats: 1, still_s: 0, up_pa: 0.0, aim_rad: 0.0 },
    Workload { name: "honey", fill_px: 60, pours: &[("honey", 3, 0.5)], rest_s: 2, body: None, flats: 1, still_s: 0, up_pa: 0.0, aim_rad: 0.0 },
    Workload {
        name: "mix",
        fill_px: 60,
        pours: &[("sand", 2, 0.35), ("honey", 2, 0.65)],
        rest_s: 2,
        body: None,
        flats: 1,
        still_s: 0,
        up_pa: 0.0,
        aim_rad: 0.0,
    },
    Workload { name: "lava", fill_px: 60, pours: &[("lava", 3, 0.5)], rest_s: 2, body: None, flats: 1, still_s: 0, up_pa: 0.0, aim_rad: 0.0 },
    Workload {
        name: "plank",
        fill_px: 110,
        pours: &[("water", 3, 0.5)],
        rest_s: 2,
        body: Some(("wood", 160, 16)),
        flats: 1,
        still_s: 0,
        up_pa: 0.0,
        aim_rad: 0.0,
    },
    Workload { name: "island", fill_px: 0, pours: &[("water", 3, 0.3)], rest_s: 2, body: None, flats: 3, still_s: 6, up_pa: 0.0, aim_rad: 0.0 },
    // 4e4 Pa straight up: at 2 s some 38k particles are over the top (apex 6.9 m, the edge 3.4, the ceiling 10.5), back
    // by 3 s; the landing splashes some over the sandbox's walls, about 1,200 leaving at the sides.
    Workload {
        name: "fountain",
        fill_px: 60,
        pours: &[("water", 1, 0.5)],
        rest_s: 5,
        body: None,
        flats: 1,
        still_s: 0,
        up_pa: 4.0e4,
        aim_rad: std::f32::consts::PI,
    },
    // pixel-game-4#89: the hose at full pressure fired down into the pool from over it, moved each second, as Robin
    // blasts on high (`jp budget blasts --pixel 0.0075`).
    Workload {
        name: "blasts",
        fill_px: 110,
        pours: &[("water", 1, 0.2), ("water", 1, 0.7), ("water", 1, 0.4), ("water", 1, 0.85), ("water", 1, 0.3)],
        rest_s: 3,
        body: None,
        flats: 1,
        still_s: 0,
        up_pa: 1.0e30,
        aim_rad: 0.0,
    },
];

/// One second's reading: the frame by phase in ms, the particles, substeps a tick and the tick's wall time waited.
struct Second {
    phases: Vec<(String, f64)>,
    np: u32,
    substeps: f64,
    wall_ms: f64,
    /// Dispatches recorded a frame: substeps a tick times a substep's, plus the picture's.
    dispatches: f64,
    /// One substep's kernels, slowest first, and the picture's after them.
    kernels: Vec<(String, f64, usize)>,
}

impl Second {
    fn total(&self) -> f64 {
        self.phases.iter().map(|p| p.1).sum()
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let path = root().join("data/budget.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut budget: Budget = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    // `--pixel 0.0075` measures at the viewer's high quality (0.005 ultra) against the same allocation.
    if let Some(px) = a.iter().position(|x| x == "--pixel").and_then(|i| a.get(i + 1)).and_then(|v| v.parse::<f32>().ok()) {
        budget.pixel_m = px;
    }
    let kernels = a.iter().any(|x| x == "--kernels");
    let names: Vec<&String> = a.iter().filter(|x| !x.starts_with("--") && x.parse::<f32>().is_err()).collect();
    let chosen: Vec<&Workload> = WORKLOADS.iter().filter(|w| if names.is_empty() { w.up_pa == 0.0 } else { names.iter().any(|x| *x == w.name) }).collect();
    if chosen.is_empty() {
        return Err(format!("no such workload; the workloads are {}", WORKLOADS.iter().map(|w| w.name).collect::<Vec<_>>().join(", ")));
    }
    let (load1, gpu_pct) = busy();
    let quiet = gpu_pct.is_none_or(|g| g < BUSY_GPU_PCT) && load1.is_none_or(|l| l < BUSY_LOAD);
    let mut adapter = String::new();
    let mut worst: Vec<(&str, Second)> = Vec::new();
    println!("workload  s  particles  sub/tick  dispatches  tick waited ms  gpu ms/frame");
    for w in chosen {
        let (name, seconds) = measure(w, &budget, &mut adapter)?;
        for (k, s) in seconds.iter().enumerate() {
            println!("{name:<8} {:>2}  {:>9}  {:>8.1}  {:>10.0}  {:>14.2}  {:>12.2}", k + 1, s.np, s.substeps, s.dispatches, s.wall_ms, s.total());
        }
        let top = seconds.into_iter().max_by(|x, y| x.total().total_cmp(&y.total())).ok_or("no seconds measured")?;
        if kernels {
            for (k, ms, n) in &top.kernels {
                println!("  {k:<24} {ms:>7.3} ms a substep, {n} dispatches");
            }
        }
        worst.push((name, top));
    }
    let (report, over) = verdict(&budget, &worst);
    let machine = format!("load {} gpu {}%", load1.map_or("?".into(), |l| format!("{l:.1}")), gpu_pct.map_or("?".into(), |g| g.to_string()));
    println!("\n{} | adapter {adapter} | {machine}{}", budget.target, if quiet { "" } else { " | BUSY: not a verdict" });
    print!("{report}");
    let line = history_line(&budget, &worst, &adapter, quiet, &machine);
    let hist = root().join("tests/history/budget.jsonl");
    let mut text = std::fs::read_to_string(&hist).unwrap_or_default();
    text.push_str(&line);
    std::fs::write(&hist, text).map_err(|e| format!("{}: {e}", hist.display()))?;
    Ok(if over.is_empty() || !quiet { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Runs one workload and reads each second.
fn measure(w: &Workload, b: &Budget, adapter: &mut String) -> Result<(&'static str, Vec<Second>), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, b.pixel_m)?;
    if w.flats <= 1 { sim.settings.sandbox_depth(); }
    let water = sim.table.id("water").ok_or("no water")?;
    let [cw, ch] = b.canvas;
    let mut look = jp_harness::look::gpu_look(&sim, sc.view);
    let c = if w.flats > 1 {
        let d = scenes::sandbox_density(b.pixel_m);
        let (c, view) = flats::island(w.flats, d, &sim.table, &sc);
        look = jp_harness::look::gpu_look(&sim, view);
        flats::look(&mut look, w.flats, d, sc.view);
        c
    } else {
        let mut c = commands_at(&sc, 0);
        c.push(Command::Fill { material: water, rect: PixelRect { x0: WALL, y0: WALL, x1: WALL + SANDBOX_W, y1: WALL + w.fill_px } });
        c
    };
    sim.advance_with(&c, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(cw, ch, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.show(&look);
    // The view as the viewer draws it, the sun on (ADR 0076).
    live.set_lighting(true);
    adapter.clone_from(&live.matter.adapter);
    if let Some((name, bw, bh)) = w.body {
        let m = sim.table.id(name).ok_or(format!("no {name} in the table"))?;
        sim.add_shape(m, WALL + SANDBOX_W / 2 - bw / 2, WALL + w.fill_px + 40, bw, bh, &vec![true; (bw * bh) as usize]).ok_or("the body would not place")?;
    }
    let mut coupling = jp_harness::bodies::Coupling::default();
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let mut plan: Vec<(Option<u16>, f32)> = (0..w.still_s).map(|_| (None, 0.5)).collect();
    for (name, secs, x) in w.pours {
        let id = sim.table.id(name).ok_or(format!("no {name} in the table"))?;
        plan.extend((0..*secs).map(|_| (Some(id.0), *x)));
    }
    plan.extend((0..w.rest_s).map(|_| (None, 0.5)));
    // The first use of each pipeline is slow on some drivers: once through before anything is read.
    live.matter.profile()?;
    live.profile_view()?;
    let mut out = Vec::new();
    for (material, x) in plan {
        let input = match material {
            Some(m) if w.flats > 1 => flats::nozzle((cw, ch), [x, 0.7], 64, m, &look),
            _ => Input {
                x: cw as f32 * x,
                y: ch as f32 * 0.15,
                pour: material.is_some(),
                push: false,
                width_px: 64,
                rows: None,
                material: material.unwrap_or(0),
                aim_rad: w.aim_rad,
                pressure_pa: w.up_pa,
            },
        };
        let (mut sub, mut wall) = (0u32, 0.0f64);
        let mut vtop = Vec::new();
        for _ in 0..hz {
            let t = Instant::now();
            if w.body.is_some() {
                coupling.tick(&mut sim, &mut live, dt);
            }
            live.tick(dt, input)?;
            live.wait()?;
            wall += t.elapsed().as_secs_f64();
            sub += live.substeps;
            vtop.push(live.vmax);
        }
        if std::env::var("VMAX").is_ok() {
            vtop.sort_by(f32::total_cmp);
            eprintln!(
                "vmax a tick: min {:.1} median {:.1} max {:.1} jet {:.1}",
                vtop[0],
                vtop[vtop.len() / 2],
                vtop[vtop.len() - 1],
                live.hose_speed(w.up_pa, 1, dt, 64)
            );
        }
        let substeps = f64::from(sub) / f64::from(hz);
        let names = live.matter.phase_names();
        let step = least(PROFILES, || live.matter.profile())?;
        let view = least(PROFILES, || live.profile_view())?;
        // Heat runs once a tick, not a substep (ADR 0045).
        let heat = least(PROFILES, || live.matter.profile_heat())?;
        if step.is_empty() {
            return Err("this adapter has no timestamp queries: the budget cannot be read".into());
        }
        let mut phases: Vec<(String, f64)> = names.iter().map(|n| (n.to_string(), substeps * phase_ms(&step, n))).collect();
        phases.push(("view".into(), phase_ms(&view, "view")));
        phases.push(("heat".into(), phase_ms(&heat, "heat")));
        // The air (ADR 0052) runs inside the heat pass, timed as its own phase.
        phases.push(("air".into(), phase_ms(&heat, "air")));
        // Sleep runs once a tick too (ADR 0050 stage B), after the substeps.
        let sleep = least(PROFILES, || live.matter.profile_sleep())?;
        phases.push(("sleep".into(), phase_ms(&sleep, "sleep")));
        // The out-of-plane loss (ADR 0138), once a tick before the substeps.
        let flat = least(PROFILES, || live.matter.profile_flatworld())?;
        phases.push(("flatworld".into(), phase_ms(&flat, "flatworld")));
        let hp = heat.iter().take_while(|e| e.0 == "heat" || e.0 == "air").count();
        let kernels = step[names.len()..].iter().chain(&view[1..]).chain(heat.iter().skip(hp)).chain(sleep.iter().skip(1)).chain(flat.iter().skip(1)).cloned().collect();
        let dispatches = substeps * live.matter.dispatches_per_substep() as f64
            + view[0].2 as f64
            + heat.iter().take(hp).map(|h| h.2 as f64).sum::<f64>()
            + sleep.first().map_or(0.0, |e| e.2 as f64)
            + flat.first().map_or(0.0, |e| e.2 as f64);
        out.push(Second { phases, np: live.particles(), substeps, wall_ms: wall * 1e3 / f64::from(hz), dispatches, kernels });
    }
    Ok((w.name, out))
}

/// Profiles taken a second, the least of each entry kept: another process on the GPU only ever adds time.
const PROFILES: usize = 5;

/// `f`'s profile `n` times, each entry the least it read.
fn least(n: usize, mut f: impl FnMut() -> Result<Vec<(String, f64, usize)>, String>) -> Result<Vec<(String, f64, usize)>, String> {
    // Kernels come sorted by time, so entries are matched by name: a name's first entry is the phase, the second the
    // kernel of that name.
    let nth = |v: &[(String, f64, usize)], k: usize| v[..k].iter().filter(|e| e.0 == v[k].0).count();
    let mut out = f()?;
    for _ in 1..n {
        let next = f()?;
        for k in 0..out.len() {
            let r = nth(&out, k);
            if let Some(x) = next.iter().enumerate().filter(|(_, e)| e.0 == out[k].0).nth(r) {
                out[k].1 = out[k].1.min(x.1.1);
            }
        }
    }
    Ok(out)
}

/// A phase's ms from a profile: phases come first, so the first entry of that name is the phase, not a kernel.
fn phase_ms(profile: &[(String, f64, usize)], name: &str) -> f64 {
    profile.iter().find(|e| e.0 == name).map_or(0.0, |e| e.1)
}

/// The table of phases against their allocations, worst second of each workload, and what is over.
fn verdict(b: &Budget, worst: &[(&str, Second)]) -> (String, Vec<String>) {
    let mut s = String::new();
    let mut over = Vec::new();
    let mut names: Vec<String> = b.phases.keys().filter(|k| *k != "reserve").cloned().collect();
    for (_, sec) in worst {
        for (n, _) in &sec.phases {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
    }
    let _ = write!(s, "{:<16}{:>7}", "ms a frame", "alloc");
    for (w, _) in worst {
        let _ = write!(s, "{w:>8}");
    }
    let _ = writeln!(s, "{:>8}{:>8}", "worst", "left");
    for n in &names {
        let alloc = b.phases.get(n).copied();
        let ms: Vec<f64> = worst.iter().map(|(_, sec)| sec.phases.iter().find(|p| &p.0 == n).map_or(0.0, |p| p.1)).collect();
        let top = ms.iter().copied().fold(0.0, f64::max);
        let _ = write!(s, "{n:<16}{:>7}", alloc.map_or("none".into(), |a| format!("{a:.2}")));
        for m in &ms {
            let _ = write!(s, "{m:>8.2}");
        }
        match alloc {
            Some(a) => {
                let _ = writeln!(s, "{top:>8.2}{:>8.2}{}", a - top, if top > a { "  OVER" } else { "" });
                if top > a {
                    over.push(format!("{n} {top:.2} of {a:.2} ms"));
                }
            }
            None => {
                let _ = writeln!(s, "{top:>8.2}{:>8}  OVER: no allocation", "-");
                over.push(format!("{n} has no allocation"));
            }
        }
    }
    let reserve = b.phases.get("reserve").copied().unwrap_or(0.0);
    let _ = writeln!(s, "{:<16}{reserve:>7.2}", "reserve");
    let allocated: f64 = b.phases.values().sum();
    if allocated > b.gpu_ms + 1e-9 {
        over.push(format!("allocations sum to {allocated:.2} of {:.2} ms", b.gpu_ms));
    }
    let totals: Vec<f64> = worst.iter().map(|(_, sec)| sec.total()).collect();
    let top = totals.iter().copied().fold(0.0, f64::max);
    let _ = write!(s, "{:<16}{:>7.2}", "gpu total", b.gpu_ms);
    for t in &totals {
        let _ = write!(s, "{t:>8.2}");
    }
    let _ = writeln!(s, "{top:>8.2}{:>8.2}", b.gpu_ms - top);
    if top > b.gpu_ms {
        over.push(format!("gpu total {top:.2} of {:.2} ms", b.gpu_ms));
    }
    let _ = writeln!(s, "{:<16}{:>7.2}  {:.0} % of the frame used at worst", "frame", b.frame_ms, 100.0 * top / b.frame_ms);
    let counts: Vec<f64> = worst.iter().map(|(_, sec)| sec.dispatches).collect();
    let most = counts.iter().copied().fold(0.0, f64::max);
    let _ = write!(s, "{:<16}{:>7.0}", "dispatches", b.dispatches);
    for c in &counts {
        let _ = write!(s, "{c:>8.0}");
    }
    let _ = writeln!(s, "{most:>8.0}{:>8.0}{}", b.dispatches - most, if most > b.dispatches { "  OVER" } else { "" });
    if most > b.dispatches {
        over.push(format!("{most:.0} dispatches a frame of {:.0}", b.dispatches));
    }
    let _ = writeln!(s, "verdict {}", if over.is_empty() { "OK".to_string() } else { format!("OVER: {}", over.join("; ")) });
    (s, over)
}

fn history_line(b: &Budget, worst: &[(&str, Second)], adapter: &str, quiet: bool, machine: &str) -> String {
    let commit = std::process::Command::new("git").args(["describe", "--always", "--dirty"]).current_dir(root()).output();
    let commit = commit.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let mut s = format!("{{\"commit\":\"{commit}\",\"adapter\":\"{adapter}\",\"quiet\":{quiet},\"machine\":\"{machine}\",\"gpu_ms\":{}", b.gpu_ms);
    for (w, sec) in worst {
        let _ = write!(s, ",\"{w}\":{{\"np\":{},\"substeps\":{:.2},\"dispatches\":{:.0},\"wall_ms\":{:.3}", sec.np, sec.substeps, sec.dispatches, sec.wall_ms);
        for (n, ms) in &sec.phases {
            let _ = write!(s, ",\"{n}\":{ms:.3}");
        }
        s.push('}');
    }
    s.push_str("}\n");
    s
}
