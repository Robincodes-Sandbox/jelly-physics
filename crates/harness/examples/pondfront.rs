//! `cargo run --release -p jp-harness --features gpu --example pondfront [material ...]`: how fast a pond pushes water
//! into a dry bed, shallow against deep, on the live GPU path at 1.5 cm (pixel-game-4#200). For every material with a
//! `pore` row (or those named): a bed 60 px deep and 80 px wide settles for 1 s, then water 2 cm (1 px) or 1 m (67 px)
//! deep is laid on it (the clock starts once it has all spawned) and kept at that depth (a row is added across the
//! tank whenever the pond is a row's worth short, at most every four ticks), and 10 s run. Every tick to `target/pondfront/<material>-<head>.csv`: the front depth (per pixel column, the
//! deepest grain under the bed's top at S >= 0.5, the median over the columns away from the walls) and liquid x U plus
//! the units held, less the water added, which must not change. At 5 and 10 s the front against Green-Ampt with ponding
//! for a dry bed, K t = F - A ln(1 + F / A), A = (h0 + psi_f) n, front F / n, and against the same capped at the stop
//! (the front stops once K (1 + A / F) / n is under a pixel in two seconds). Non-zero if the balance changes.
//!
//! `-- --liquid oil sand soil` ponds another liquid (pixel-game-4#193 M1): K and psi_f are the pair's
//! (jp_materials `pair`, Leverett-scaled from water's), the units held are those under the liquid's slot byte, and
//! units under any other byte must stay 0. A liquid the grain does not take (mercury, crude) must hold 0 every tick.
//! A still at 10 s to `~/Movies/jelly-wetting/mixture/`.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);
const VMAX_STOP_M_S: f32 = 50.0;
const SETTLE_S: f32 = 1.0;
const RUN_S: f32 = 10.0;
const BED_PX: i32 = 60;
const HEADS_M: [f32; 2] = [0.02, 1.0];
/// Columns this close to a wall are left out of the front.
const WALL_PX: i32 = 4;

fn wall(live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    live.set_ground(x0, y0, w, h, &vec![ROCK; w * h]);
}

/// Green-Ampt with ponding for a dry bed: F at `t` from K t = F - A ln(1 + F / A), by bisection.
fn green_ampt(k: f64, a: f64, t: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 10.0);
    for _ in 0..200 {
        let f = 0.5 * (lo + hi);
        if f - a * (1.0 + f / a).ln() < k * t { lo = f } else { hi = f }
    }
    0.5 * (lo + hi)
}

fn median(mut v: Vec<i32>) -> i32 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[v.len() / 2]
}

/// Measured front at 5 and 10 s, Green-Ampt at 5 and 10 s, the same capped at the stop, and whether mass held.
type Front = (f64, f64, f64, f64, f64, f64, bool);

fn run(name: &str, liquid: &str, head_m: f32) -> Result<Front, String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let mat = sim.table.id(name).ok_or("no such material")?;
    let water = sim.table.id(liquid).ok_or("no such liquid")?;
    let m = sim.table.get(mat).ok_or("no row")?.clone();
    let m = &m;
    let pore = m.pore.ok_or("holds no water")?;
    let wm = sim.table.get(water).ok_or("no liquid row")?;
    let reference = sim.table.get(sim.table.id(&sim.settings.pore.reference).ok_or("no reference")?).ok_or("no reference row")?;
    let pair = jp_materials::takes(m, wm, reference, &sim.settings);
    let k = f64::from(pair.map_or(0.0, |p| p.k_sat_m_s));
    let psi = pair.map_or(0.0, |p| p.suction_m);
    let n = f64::from(pore.porosity);
    let cap = (pore.porosity * (1u32 << 23) as f32).floor() as f64;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.dry_start();
    // The liquid's slot byte, 0 for one no grain takes.
    let slot = live.pore_fluids().iter().position(|&f| f == water.0).map_or(0, |i| i as u32 + 1);
    let mine = move |w: u32| u64::from(slot != 0 && w >> 24 == slot);
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let h_px = ((head_m / s).round() as i32).max(1);
    let (x0, x1, floor) = (104, 184, 4);
    wall(&mut live, 100, floor, x0, floor + BED_PX + h_px + 12);
    wall(&mut live, x1, floor, x1 + 4, floor + BED_PX + h_px + 12);
    live.place(x0, floor, x1, floor + BED_PX, mat.0);
    let idle = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, aim_rad: 0.0, pressure_pa: 0.0 };
    for _ in 0..(SETTLE_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
    }
    let q = live.read_particles_of()?;
    let mut tops: BTreeMap<i32, i32> = BTreeMap::new();
    for &([x, y, _, _], mm) in &q {
        if mm == mat.0 {
            let e = tops.entry((x / s).floor() as i32).or_insert(i32::MIN);
            *e = (*e).max((y / s).floor() as i32);
        }
    }
    let top = median(tops.values().copied().collect()) + 1;
    live.place(x0, top, x1, top + h_px, water.0);
    let width = (x1 - x0) as u64;
    let w0 = width * h_px as u64;
    // The water spawns over a tick or two: the clock and the balance start once it is all in.
    for _ in 0..30 {
        live.tick(dt, idle)?;
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        let nw = q.iter().filter(|(_, mm)| *mm == water.0).count() as u64;
        let held = st.iter().map(|&(_, w)| u64::from(w & 0x00ff_ffff) * mine(w)).sum::<u64>();
        if nw + held.div_ceil(1 << 23) >= w0 {
            break;
        }
    }
    let out = Path::new("target/pondfront");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut csv = String::from("t_s,front_px,liquid_n,balance,held_units\n");
    let (mut all0, mut added, mut mass_ok) = (None, 0u64, true);
    let mut last = 0u32;
    let (mut at5, mut at10) = (0f64, 0f64);
    for kk in 1..=(RUN_S * hz as f32) as u32 {
        let t = kk as f32 * dt;
        live.tick(dt, idle)?;
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite()) || p[2].hypot(p[3]) > VMAX_STOP_M_S) {
            return Err(format!("runaway or substep guard at {t}s"));
        }
        let mut deep: BTreeMap<i32, i32> = BTreeMap::new();
        let (mut nw, mut units, mut other) = (0u64, 0u64, 0u64);
        for (&([x, y, _, _], mm), &(_, w)) in q.iter().zip(&st) {
            units += u64::from(w & 0x00ff_ffff) * mine(w);
            if m.family == jp_materials::Family::Granular && w >> 24 != 0 && mine(w) == 0 && mm == mat.0 {
                other += u64::from(w & 0x00ff_ffff);
            }
            if mm == water.0 {
                nw += 1;
            }
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            if mm != mat.0 || px < x0 + WALL_PX || px >= x1 - WALL_PX || py >= top {
                continue;
            }
            let sv = f64::from(w & 0x00ff_ffff) * mine(w) as f64 / cap;
            let e = deep.entry(px).or_insert(0);
            if sv >= 0.5 {
                *e = (*e).max(top - py);
            }
        }
        let front = median(deep.values().copied().collect());
        let all = nw * (1 << 23) + units - added * (1 << 23);
        if *all0.get_or_insert(all) != all || other != 0 || (slot == 0 && units != 0) {
            mass_ok = false;
        }
        let _ = writeln!(csv, "{t:.4},{front},{nw},{all},{units}");
        if kk == (5.0 * hz as f32) as u32 {
            at5 = f64::from(front);
        }
        if kk == (RUN_S * hz as f32) as u32 {
            at10 = f64::from(front);
            if liquid != "water" {
                let movies = Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join("Movies/jelly-wetting/mixture");
                std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
                let (cw, ch, rgba) = live.capture()?;
                let still = jp_render::Image { w: cw as usize, h: ch as usize, rgba };
                jp_harness::media::png(&movies.join(format!("{liquid}-{name}-{}cm-10s.png", (head_m * 100.0).round())), &still, 1)?;
            }
        }
        // Keep the head: a row across the tank whenever the pond is a row short, and not again until it has spawned.
        if nw + width <= w0 && kk >= last + 4 {
            live.place(x0, top + h_px, x1, top + h_px + 1, water.0);
            added += width;
            last = kk;
        }
    }
    let tag = if liquid == "water" { String::new() } else { format!("{liquid}-") };
    std::fs::write(out.join(format!("{tag}{name}-{}cm.csv", (head_m * 100.0).round())), csv).map_err(|e| e.to_string())?;
    if let Some((ticks, words, differ)) = live.pore_parity() {
        println!("    pore parity against 7d201c7: {ticks} ticks, {words} cell words, {differ} differ");
    }
    if pair.is_none() {
        return Ok((at5, at10, 0.0, 0.0, 0.0, 0.0, mass_ok));
    }
    let a = (f64::from(head_m) + f64::from(psi)) * n;
    let px = f64::from(s);
    // The stop: K (1 + A / F) / n >= px / 2 s, so F <= A / (px n / 2 K - 1).
    let stop = if px * n / (2.0 * k) > 1.0 { a / (px * n / (2.0 * k) - 1.0) } else { f64::INFINITY };
    let ga = |t: f64| green_ampt(k, a, t) / n / px;
    let capped = |t: f64| green_ampt(k, a, t).min(stop) / n / px;
    Ok((at5, at10, ga(5.0), ga(10.0), capped(5.0), capped(10.0), mass_ok))
}

fn main() -> Result<(), String> {
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    let liquid = match names.iter().position(|a| a == "--liquid") {
        Some(i) if i + 1 < names.len() => {
            let l = names.remove(i + 1);
            names.remove(i);
            l
        }
        _ => "water".to_string(),
    };
    let sim = new_sim(SceneId::Sandbox, 0.015)?.0;
    let all: Vec<String> = (1..=sim.table.len() as u16)
        .filter_map(|id| sim.table.get(jp_materials::MaterialId(id)))
        .filter(|m| m.pore.is_some() && m.family == jp_materials::Family::Granular && m.soluble_in.is_none() && m.expansion_per_k == 0.0)
        .map(|m| m.name.clone())
        .collect();
    let pick: Vec<String> = if names.is_empty() { all } else { names };
    let mut ok = true;
    println!("pondfront ({liquid}): front depth in px; Green-Ampt with ponding for a dry bed, and the same capped at the stop");
    for name in &pick {
        for &h in &HEADS_M {
            let (m5, m10, g5, g10, c5, c10, mass) = run(name, &liquid, h)?;
            ok &= mass;
            if g5 == 0.0 {
                let held = if mass { "held 0 units every tick, mass exact" } else { "HELD SOME or mass CHANGED" };
                println!("  {name} under {:.0} cm: walled out (no pair), front 5 s {m5:.0} px, 10 s {m10:.0} px; {held}", h * 100.0);
                continue;
            }
            println!(
                "  {name} under {:.0} cm: 5 s {m5:.0} px (GA {g5:.2}, ratio {:.2}; capped {c5:.2}, ratio {:.2}), 10 s {m10:.0} px (GA {g10:.2}, ratio {:.2}; capped {c10:.2}, ratio {:.2}); mass {}",
                h * 100.0,
                m5 / g5,
                m5 / c5,
                m10 / g10,
                m10 / c10,
                if mass { "exact" } else { "CHANGED" }
            );
        }
    }
    if ok { Ok(()) } else { Err("pondfront: mass changed, or a grain held a liquid it should not".into()) }
}
