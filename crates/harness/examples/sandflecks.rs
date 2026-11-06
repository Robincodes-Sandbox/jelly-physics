//! `cargo run --release -p jp-harness --features gpu --example sandflecks -- [dry|saturated] [wide|narrow]`: the viewer's
//! POOL start (water 110 px deep across the 400 px sandbox) with sand poured in by the hose at its tap step, as Robin did
//! on the wetting branch (pixel-game-4#216). `wide` is a 24 px nozzle for 3 s, `narrow` a 6 px one for 12 s (the same
//! sand, a quarter the flow); the sand spawns dry or saturated (the water-content control). 1 s to settle the pool, the
//! pour, then 6 s. Every 0.1 s to `target/sandflecks/<case>.csv`, from the particles and from view.wgsl's own words
//! (`Live::read_view`), never the colours:
//! - the pile: per pixel column its top, the highest pixel with 5 or more grains in the 3 by 3 round it; its
//!   footprint, the pixels from the floor up to that top. Free water particles in the footprint, the pixels there drawn
//!   in the water's colours (the liquid's body, a drop, or an empty pixel filled from the liquid) and how many of those
//!   have a water particle in them or within one pixel, and the pixels with a grain in them drawn as anything else;
//! - the rest of the sand under water: grains outside the footprint (in suspension or falling), their mean S;
//! - the books: the sand's count (never changes once poured), and water particles x U plus the units held less what
//!   the pour spawned held, which must not change.
//! Stills of the tank to `~/Movies/jelly-wetting/216/<tag>-<case>.png` (`JELLY_TAG`, default `run`).
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::fmt::Write as _;
use std::path::Path;

const VMAX_STOP_M_S: f32 = 50.0;
const SETTLE_S: f32 = 1.0;
const AFTER_S: f32 = 6.0;
/// The sandbox's inside (starts.js: WALL 4, 400 by 220) and the POOL start's water, 110 px deep.
const WALL: i32 = 4;
const BOX_W: i32 = 400;
const POOL_H: i32 = 110;
/// hose.js: 24 steps, TAP_STEP 6, the pressure even in its logarithm between `hose_range`'s ends.
const STEPS: f32 = 24.0;
const TAP_STEP: f32 = 6.0;
/// Grains in the 3 by 3 round a pixel for it to be the pile, not grains in suspension.
const PILE_NEAR: u32 = 5;
const SAMPLE_S: f32 = 0.1;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let saturated = a.iter().any(|v| v == "saturated");
    let narrow = a.iter().any(|v| v == "narrow");
    let case = format!("{}-{}", if saturated { "saturated" } else { "dry" }, if narrow { "narrow" } else { "wide" });
    let (width, pour_s) = if narrow { (6u32, 12.0f32) } else { (24, 3.0) };
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let sand = sim.table.id("sand").ok_or("no sand")?;
    let water = sim.table.id("water").ok_or("no water")?;
    let porosity = sim.table.get(sand).and_then(|m| m.pore).ok_or("sand holds no water")?.porosity;
    let unit = f64::from(1u32 << 23);
    let cap = (f64::from(porosity) * unit).floor();
    let spawn_s = if saturated { 1.0f32 } else { 0.0 };
    // pour.wgsl: floor(S x porosity x U) units on each grain it spawns.
    let each = (spawn_s * porosity * (1u32 << 23) as f32).floor() as u64;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 600_000)?;
    live.dry_start();
    live.show(&jp_harness::look::gpu_look(&sim, sc.view));
    live.set_spawn_saturation(spawn_s);
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (x0, x1, floor) = (WALL, WALL + BOX_W, WALL);
    live.place(x0, floor, x1, floor + POOL_H, water.0);
    let idle = Input::default();
    for _ in 0..(SETTLE_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
    }
    let [lo, hi] = live.hose_range(dt, width);
    let pressure_pa = lo * (hi / lo).powf(TAP_STEP / (STEPS - 1.0));
    let (sx, sy) = live.screen_at((x0 + BOX_W / 2) as f32, (floor + 190) as f32);
    let pouring = Input { x: sx, y: sy, pour: true, width_px: width, material: sand.0, pressure_pa, ..idle };
    let (vx0, vy0, bg) = live.view_origin();
    let out = Path::new("target/sandflecks");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let tag = std::env::var("JELLY_TAG").unwrap_or_else(|_| "run".into());
    let movies = Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join("Movies/jelly-wetting/216");
    std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
    let mut csv = String::from(
        "t_s,sand_n,water_n,pile_px,pile_grains,pile_free_water,pile_water_drawn,pile_water_drawn_near_particle,grain_px_drawn_other,\
         outside_grains,outside_mean_s,pile_mean_s,balance_less_spawned\n",
    );
    let (mut books0, mut books_ok, mut sand_after) = (None::<i128>, true, None::<u32>);
    let mut sand_ok = true;
    let mut last = String::new();
    let (w, h) = (BOX_W as usize, 230usize);
    let every = ((SAMPLE_S * hz as f32).round() as u32).max(1);
    let total = ((pour_s + AFTER_S) * hz as f32) as u32;
    for k in 1..=total {
        let t = k as f32 * dt;
        live.tick(dt, if t <= pour_s { pouring } else { idle })?;
        if k % every != 0 && k != total {
            continue;
        }
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite()) || p[2].hypot(p[3]) > VMAX_STOP_M_S) {
            return Err(format!("runaway or substep guard at {t}s"));
        }
        // Per pixel of the tank: grains and water particles in it, from the bottom left of the inside.
        let mut grains = vec![0u32; w * h];
        let mut wet = vec![0u32; w * h];
        let (mut ns, mut nw, mut units) = (0u32, 0u64, 0u64);
        let at = |x: f32, y: f32| -> Option<usize> {
            let (px, py) = ((x / s).floor() as i32 - x0, (y / s).floor() as i32 - floor);
            (px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h).then(|| py as usize * w + px as usize)
        };
        for (&([x, y, _, _], m), &(_, sw)) in q.iter().zip(&st) {
            units += u64::from(sw & 0x00ff_ffff) * u64::from(sw >> 24 == 1);
            if m == sand.0 {
                ns += 1;
                if let Some(c) = at(x, y) {
                    grains[c] += 1;
                }
            } else if m == water.0 {
                nw += 1;
                if let Some(c) = at(x, y) {
                    wet[c] += 1;
                }
            }
        }
        // The pile's top per column: the highest pixel with PILE_NEAR grains round it.
        let near = |g: &[u32], x: usize, y: usize| -> u32 {
            let mut n = 0;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h {
                        n += g[b as usize * w + a as usize];
                    }
                }
            }
            n
        };
        let tops: Vec<Option<usize>> = (0..w).map(|x| (0..h).rev().find(|&y| near(&grains, x, y) >= PILE_NEAR)).collect();
        let v = live.read_view()?;
        let vc = |x: usize, y: usize| -> Option<usize> {
            let (a, b) = (x as i32 + x0 - vx0, y as i32 + floor - vy0);
            (a >= 0 && b >= 0 && (a as u32) < v.w && (b as u32) < v.h).then(|| b as usize * v.w as usize + a as usize)
        };
        let (mut pile_px, mut pile_g, mut pile_free, mut pile_drawn, mut pile_drawn_near, mut grain_other) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
        let mut in_pile = vec![false; w * h];
        for x in 0..w {
            let Some(top) = tops[x] else { continue };
            for y in 0..=top {
                let c = y * w + x;
                in_pile[c] = true;
                pile_px += 1;
                pile_g += grains[c];
                pile_free += wet[c];
                let Some(vi) = vc(x, y) else { continue };
                if v.liquid_drawn(vi, bg) {
                    pile_drawn += 1;
                    if near(&wet, x, y) > 0 {
                        pile_drawn_near += 1;
                    }
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                let c = y * w + x;
                if grains[c] > 0 && vc(x, y).is_some_and(|vi| (v.flags[vi] >> 8) & 63 == 0) {
                    grain_other += 1;
                }
            }
        }
        let (mut out_n, mut out_s, mut pile_s) = (0u32, 0f64, 0f64);
        for (&([x, y, _, _], m), &(_, sw)) in q.iter().zip(&st) {
            if m != sand.0 {
                continue;
            }
            let sv = f64::from(sw & 0x00ff_ffff) * f64::from(u8::from(sw >> 24 == 1)) / cap;
            match at(x, y) {
                Some(c) if in_pile[c] => pile_s += sv,
                Some(c) if (c / w) < POOL_H as usize + 10 => {
                    out_n += 1;
                    out_s += sv;
                }
                _ => {}
            }
        }
        let books = i128::from(nw) * (1i128 << 23) + i128::from(units) - i128::from(ns) * i128::from(each);
        books_ok &= *books0.get_or_insert(books) == books;
        if t > pour_s + 0.5 {
            sand_ok &= *sand_after.get_or_insert(ns) == ns;
        }
        let row = format!(
            "{t:.2},{ns},{nw},{pile_px},{pile_g},{pile_free},{pile_drawn},{pile_drawn_near},{grain_other},{out_n},{:.3},{:.3},{books}",
            out_s / f64::from(out_n.max(1)),
            pile_s / f64::from(pile_g.max(1)),
        );
        let _ = writeln!(csv, "{row}");
        last = row;
        let whole = |a: f32| (t - a).abs() < 0.5 * dt;
        if whole(pour_s) || k == total {
            let (cw, chh, rgba) = live.capture()?;
            let when = if k == total { "end" } else { "pour-end" };
            media::png(&movies.join(format!("{tag}-{case}-{when}.png")), &jp_render::Image { w: cw as usize, h: chh as usize, rgba }, 1)?;
        }
    }
    std::fs::write(out.join(format!("{case}.csv")), csv).map_err(|e| e.to_string())?;
    println!("sandflecks {case}: last sample");
    println!("  t_s,sand_n,water_n,pile_px,pile_grains,pile_free_water,pile_water_drawn,pile_water_drawn_near_particle,grain_px_drawn_other,outside_grains,outside_mean_s,pile_mean_s,balance_less_spawned");
    println!("  {last}");
    println!("  water books {}, sand count after the pour {}", if books_ok { "exact" } else { "CHANGED" }, if sand_ok { "constant" } else { "CHANGED" });
    if books_ok && sand_ok { Ok(()) } else { Err("sandflecks: books changed".into()) }
}
