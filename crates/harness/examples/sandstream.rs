//! `cargo run --release -p jp-harness --features gpu --example sandstream`: a stream of dry sand thrown in an arc into a
//! pool on the live GPU path at 1.5 cm (pixel-game-4#199). A tank 120 px wide with water 40 px deep settles for 1 s,
//! then for 2 s a packed stream of sand 16 px deep leaves a point 70 px left of the tank and 66 px over the water at
//! 2.5 m/s across, and falls into the pool; 3 s more. Every tick, each grain's saturation S (held over porosity x U) against
//! its height over the pool's free surface (the median top of the water in the tank's columns before the pour). A grain
//! 3 px or more over the surface, still moving across at 1 m/s or more and with no water over it in its 2 px column
//! or in the cell under it (before the tick or after, and where it was before the tick) is in flight in the air: the sand is poured dry, so its S must stay 0. When one is wetted, the
//! cell it is in and its column are printed as pore.wgsl's `column` sees them (grains and liquid per 2 px cell, from the
//! readback after the tick, and before it, since the water it took is gone). Per tick to `target/sandstream/air.csv`:
//! grains in the air, how many hold water, their highest S, and liquid x U plus the units held, which must not change.
//! Non-zero if any grain in the air holds water or the balance changes. Still to `~/Movies/jelly-wetting/after/`.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);
const VMAX_STOP_M_S: f32 = 50.0;
const SETTLE_S: f32 = 1.0;
const POUR_S: f32 = 2.0;
const RUN_S: f32 = 5.0;
/// Over the surface by this many pixels, a grain is in the air.
const AIR_PX: i32 = 3;
const BED: i32 = 2;
/// A grain still moving across at this speed or more is in flight (thrown at 2.5 m/s).
const FLIGHT_M_S: f32 = 1.0;
/// The stream's height in pixels, packed: three columns a tick at 2.5 m/s fill it, as the viewer's hose does.
const STREAM_PX: i32 = 16;

fn wall(live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    live.set_ground(x0, y0, w, h, &vec![ROCK; w * h]);
}

/// Grains and liquid per 2 px cell, as `gather` counts them.
fn cells(q: &[([f32; 4], u16)], s: f32, sand: u16, water: u16) -> BTreeMap<(i32, i32), (i32, i32)> {
    let mut c: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
    for &([x, y, _, _], m) in q {
        let k = (((x / s).floor() as i32).div_euclid(2), ((y / s).floor() as i32).div_euclid(2));
        let e = c.entry(k).or_default();
        if m == sand {
            e.0 += 1;
        } else if m == water {
            e.1 += 1;
        }
    }
    c
}

/// Column `i` from row `hi` down to `lo` as `column` walks it: per cell "grains/liquid", the surface (the first cell of
/// BED grains) marked with a `*`.
fn column(c: &BTreeMap<(i32, i32), (i32, i32)>, i: i32, hi: i32, lo: i32) -> String {
    let mut out = String::new();
    let mut found = false;
    for j in (lo..=hi).rev() {
        let (g, l) = c.get(&(i, j)).copied().unwrap_or_default();
        if g == 0 && l == 0 {
            out.push_str(" .");
            continue;
        }
        let mark = if !found && g >= BED {
            found = true;
            "*"
        } else {
            ""
        };
        let _ = write!(out, " {j}:{g}/{l}{mark}");
    }
    out
}

fn main() -> Result<(), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let water = sim.table.id("water").ok_or("no water")?;
    let porosity = sim.table.get(sand).and_then(|m| m.pore).ok_or("sand holds no water")?.porosity;
    let cap = (porosity * (1u32 << 23) as f32).floor() as f64;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.dry_start();
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (x0, x1, floor, depth) = (104, 224, 4, 40);
    wall(&mut live, 100, floor, 104, floor + depth + 10);
    wall(&mut live, 224, floor, 228, floor + depth + 10);
    live.place(x0, floor, x1, floor + depth, water.0);
    let idle = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, aim_rad: 0.0, pressure_pa: 0.0 };
    // Time a tick, the GPU waited on, readbacks left out: the pool alone while it settles, then the run with the stream.
    let (mut settle_s, mut run_s) = (0f64, 0f64);
    let settle_n = (SETTLE_S * hz as f32) as u32;
    for _ in 0..settle_n {
        let t0 = Instant::now();
        live.tick(dt, idle)?;
        live.wait()?;
        settle_s += t0.elapsed().as_secs_f64();
    }
    let q = live.read_particles_of()?;
    let mut tops: BTreeMap<i32, i32> = BTreeMap::new();
    for &([x, y, _, _], m) in &q {
        if m == water.0 {
            let e = tops.entry((x / s).floor() as i32).or_insert(i32::MIN);
            *e = (*e).max((y / s).floor() as i32);
        }
    }
    let mut t: Vec<i32> = tops.values().copied().collect();
    t.sort_unstable();
    let surf = t[t.len() / 2];
    println!("sandstream: pool surface at y {surf} px (median of {} columns)", t.len());
    let (sx, sy, vx) = (x0 as f32 - 70.0, (surf + 66) as f32, 2.5f32);
    let out = Path::new("target/sandstream");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let movies = Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join("Movies/jelly-wetting/after");
    std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
    let mut csv = String::from("t_s,sand_n,air_n,air_wet,air_max_s,balance\n");
    let (mut all0, mut mass_ok, mut wet_air, mut max_air, mut shown) = (None, true, 0u32, 0f64, 0u32);
    let (mut under_n, mut under_wet) = (0u32, 0u32);
    let mut by_h: BTreeMap<i32, (u32, u32, f64)> = BTreeMap::new();
    let mut prev = cells(&q, s, sand.0, water.0);
    for k in 1..=(RUN_S * hz as f32) as u32 {
        let t = k as f32 * dt;
        if t <= POUR_S {
            for dy in 0..STREAM_PX {
                for dx in 0..3 {
                    live.place_moving(sx - dx as f32, sy + dy as f32, vx, 0.0, sand.0);
                }
            }
        }
        let t0 = Instant::now();
        live.tick(dt, idle)?;
        live.wait()?;
        run_s += t0.elapsed().as_secs_f64();
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite()) || p[2].hypot(p[3]) > VMAX_STOP_M_S) {
            return Err(format!("runaway or substep guard at {t}s"));
        }
        let now = cells(&q, s, sand.0, water.0);
        // The top of the water in each 2 px column, before the tick and after (the water a grain took is gone after).
        let top = |c: &BTreeMap<(i32, i32), (i32, i32)>| {
            let mut t: BTreeMap<i32, i32> = BTreeMap::new();
            for (&(i, j), &(_, l)) in c {
                if l > 0 {
                    let e = t.entry(i).or_insert(i32::MIN);
                    *e = (*e).max(j);
                }
            }
            t
        };
        let (top0, top1) = (top(&prev), top(&now));
        let (mut nw, mut ns, mut units, mut air, mut air_wet, mut air_max) = (0u64, 0u32, 0u64, 0u32, 0u32, 0f64);
        for (&([x, y, vx, vy], m), &(_, w)) in q.iter().zip(&st) {
            units += u64::from(w & 0x00ff_ffff) * u64::from(w >> 24 == 1);
            if m == water.0 {
                nw += 1;
            }
            if m != sand.0 {
                continue;
            }
            ns += 1;
            let sv = f64::from(w & 0x00ff_ffff) * f64::from(u8::from(w >> 24 == 1)) / cap;
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            let h = py - surf;
            if t > POUR_S + 1.0 {
                continue;
            }
            if vx >= FLIGHT_M_S {
                let b = by_h.entry(h.clamp(-40, 70).div_euclid(5) * 5).or_default();
                b.0 += 1;
                b.1 += u32::from(sv > 0.0);
                b.2 = b.2.max(sv);
            }
            // In flight: over the surface and still moving across as thrown, so never yet in the pool; a grain of the
            // heap that has grown out of the water was wetted in it and is not counted.
            if h < AIR_PX || vx < FLIGHT_M_S {
                continue;
            }
            // Under water all the same where the pool has risen round the stream: water over it in its column, or in
            // the cell under its own (the splash at the stream's edge, where a grain dipped in comes back out), now or
            // where it was before the tick (it crosses a column in a tick or so, and the pool is higher by the wall).
            let (ci, cj) = (px.div_euclid(2), py.div_euclid(2));
            let (pi, pj) = ((((x - vx * dt) / s).floor() as i32).div_euclid(2), (((y - vy * dt) / s).floor() as i32).div_euclid(2));
            if [&top0, &top1].iter().any(|t| t.get(&ci).is_some_and(|&j| j + 1 >= cj)) || top0.get(&pi).is_some_and(|&j| j + 1 >= pj) {
                under_n += 1;
                under_wet += u32::from(sv > 0.0);
                continue;
            }
            air += 1;
            if sv > 0.0 {
                air_wet += 1;
                air_max = air_max.max(sv);
                if shown < 12 {
                    shown += 1;
                    let lo = surf.div_euclid(2) - 4;
                    println!("  t {t:.3} s: grain at ({px}, {py}) px, {h} px over the surface, S {sv:.3}; cell ({ci}, {cj})");
                    println!("    before, the column it came from ({pi}, {pj}):{}", column(&prev, pi, cj + 3, lo));
                    println!("    before:{}", column(&prev, ci, cj + 3, lo));
                    println!("    after: {}", column(&now, ci, cj + 3, lo));
                }
            }
        }
        wet_air += air_wet;
        max_air = max_air.max(air_max);
        let all = nw * (1 << 23) + units;
        if *all0.get_or_insert(all) != all {
            mass_ok = false;
        }
        let _ = writeln!(csv, "{t:.4},{ns},{air},{air_wet},{air_max:.4},{all}");
        if k == (POUR_S * 0.75 * hz as f32) as u32 {
            let (cw, ch, rgba) = live.capture()?;
            media::png(&movies.join("sandstream-1.5s.png"), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
        }
        prev = now;
    }
    std::fs::write(out.join("air.csv"), csv).map_err(|e| e.to_string())?;
    println!("  grains moving across at 1 m/s or more, by height over the surface (5 px bands, to 1 s after the pour): grain-ticks, wetted, highest S");
    for (h, (n, wn, mx)) in &by_h {
        println!("    {h:4} px: {n:6} {wn:6} {mx:.3}");
    }
    println!(
        "  grain-ticks in flight over the surface but with water over them in their column (the pool risen round the stream): {under_n}, wetted {under_wet}"
    );
    let run_n = (RUN_S * hz as f32) as u32;
    println!(
        "sandstream: ms a tick, GPU waited, readbacks out: pool settling {:.3} ({settle_n} ticks), stream run {:.3} ({run_n} ticks)",
        1e3 * settle_s / f64::from(settle_n.max(1)),
        1e3 * run_s / f64::from(run_n.max(1))
    );
    println!(
        "sandstream: grain-ticks in flight in the air holding water {wet_air}, highest S in flight {max_air:.3}; mass {}",
        if mass_ok { "exact" } else { "CHANGED" }
    );
    if mass_ok && wet_air == 0 { Ok(()) } else { Err("sandstream failed".into()) }
}
