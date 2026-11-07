//! `cargo run --release -p jp-harness --features gpu --example sandflecks -- [dry|saturated] [wide|narrow] [under]`: the viewer's
//! POOL start (water 110 px deep across the 400 px sandbox) with sand poured in by the hose at its tap step, as Robin did
//! on the wetting branch (pixel-game-4#216). `wide` is a 24 px nozzle for 3 s, `narrow` a 6 px one for 12 s (the same
//! sand, a quarter the flow); the sand spawns dry or saturated (the water-content control). 1 s to settle the pool, the
//! pour, then 6 s. `under` puts the nozzle 40 px under the surface, as in Robin's third frame. Every 0.1 s to
//! `target/sandflecks/<case>.csv`, from the particles and from view.wgsl's own words (`Live::read_view`), never the
//! colours:
//! - the pile: per pixel column its top, the highest pixel with 5 or more grains in the 3 by 3 round it; its
//!   footprint, the pixels from the floor up to that top. Free water particles in the footprint, the pixels there drawn
//!   in the water's colours (the liquid's body, a drop, or an empty pixel filled from the liquid) and how many of those
//!   have a water particle in them or within one pixel, and those under the top 3 rows (`SKIN`); the pixels there
//!   drawn as the background (holes); and the pixels with a grain in them drawn as anything else;
//! - the rest of the sand under water: grains outside the footprint (in suspension or falling), their mean S;
//! - the books: the sand's count (never changes once poured), and water particles x U plus the units held less what
//!   the pour spawned held, which must not change.
//! - the stream, while it pours: in a band of rows in the air over the pool and one in the water over the pile, within
//!   STREAM_HALF px of the nozzle, per row the grains, the stream's width (its outermost grains), the share of the
//!   pixels across that width view.wgsl draws as a grain and as the liquid, and the grains' mean speed; and in the water
//!   band, how much brighter (R + G + B) the liquid-drawn pixels within SHAFT_HALF of the nozzle's middle are than
//!   those SHAFT_OFF to SHAFT_OFF + 8 px either side, the same rows: the pale shaft under a falling stream.
//!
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
/// The pile's skin: its top 3 rows meet the pool's water over the bed, which is free water, not a fleck inside it. In the
/// dry-wide recording 179 of the 266 water-drawn pile pixels left by the first fix were in the top 3 rows, open above.
const SKIN: usize = 3;
const SAMPLE_S: f32 = 0.1;
/// The stream's bands, rows over the floor: in the air from 15 to 35 px over the pool, in the water from 60 to 95 px
/// (over the pile, under the surface); and how far either side of the nozzle's middle to look.
const AIR_BAND: (usize, usize) = (POOL_H as usize + 15, POOL_H as usize + 35);
const WATER_BAND: (usize, usize) = (60, 95);
const STREAM_HALF: usize = 30;
const SHAFT_HALF: usize = 4;
const SHAFT_OFF: usize = 20;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let saturated = a.iter().any(|v| v == "saturated");
    let narrow = a.iter().any(|v| v == "narrow");
    let under = a.iter().any(|v| v == "under");
    let case = format!("{}-{}{}", if saturated { "saturated" } else { "dry" }, if narrow { "narrow" } else { "wide" }, if under { "-under" } else { "" });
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
    let (sx, sy) = live.screen_at((x0 + BOX_W / 2) as f32, (floor + if under { POOL_H - 40 } else { 190 }) as f32);
    let pouring = Input { x: sx, y: sy, pour: true, width_px: width, material: sand.0, pressure_pa, ..idle };
    let (vx0, vy0, bg) = live.view_origin();
    let out = Path::new("target/sandflecks");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let tag = std::env::var("JELLY_TAG").unwrap_or_else(|_| "run".into());
    let movies = Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join("Movies/jelly-wetting/216");
    std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
    let mut csv = String::from(
        "t_s,sand_n,water_n,pile_px,pile_grains,pile_free_water,pile_water_drawn,pile_water_drawn_near_particle,pile_water_drawn_deep,pile_bg,grain_px_drawn_other,\
         outside_grains,outside_mean_s,pile_mean_s,balance_less_spawned,\
         air_grains_row,air_width,air_grain_drawn,air_liquid_drawn,air_speed,water_grains_row,water_width,water_grain_drawn,water_liquid_drawn,water_speed,water_shaft\n",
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
        let mut speed = vec![0f32; w * h];
        let mut wet = vec![0u32; w * h];
        let (mut ns, mut nw, mut units) = (0u32, 0u64, 0u64);
        let at = |x: f32, y: f32| -> Option<usize> {
            let (px, py) = ((x / s).floor() as i32 - x0, (y / s).floor() as i32 - floor);
            (px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h).then(|| py as usize * w + px as usize)
        };
        for (&([x, y, vx, vy], m), &(_, sw)) in q.iter().zip(&st) {
            units += u64::from(sw & 0x00ff_ffff) * u64::from(sw >> 24 == 1);
            if m == sand.0 {
                ns += 1;
                if let Some(c) = at(x, y) {
                    grains[c] += 1;
                    speed[c] += vx.hypot(vy);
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
        let (mut pile_px, mut pile_g, mut pile_free, mut pile_drawn, mut pile_drawn_near, mut pile_drawn_deep, mut pile_bg, mut grain_other) =
            (0u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
        let mut in_pile = vec![false; w * h];
        for (x, top) in tops.iter().enumerate() {
            let &Some(top) = top else { continue };
            for y in 0..=top {
                let c = y * w + x;
                in_pile[c] = true;
                pile_px += 1;
                pile_g += grains[c];
                pile_free += wet[c];
                let Some(vi) = vc(x, y) else { continue };
                if (v.flags[vi] >> 8) & 63 == 0 && (v.img[vi] == 0 || v.img[vi] & 0xff_ffff == bg & 0xff_ffff) {
                    pile_bg += 1;
                }
                if v.liquid_drawn(vi, bg) {
                    pile_drawn += 1;
                    if near(&wet, x, y) > 0 {
                        pile_drawn_near += 1;
                    }
                    if top - y >= SKIN {
                        pile_drawn_deep += 1;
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
        // The stream, per band: per row its grains and width, and how the pixels across it are drawn.
        let band = |(lo, hi): (usize, usize)| -> [f64; 5] {
            let (mut rows, mut g, mut wsum, mut gd, mut ld, mut vs) = (0u32, 0u32, 0u32, 0u32, 0u32, 0f32);
            let mid = w / 2;
            for y in lo..hi {
                let xs: Vec<usize> = (mid - STREAM_HALF..=mid + STREAM_HALF).filter(|&x| grains[y * w + x] > 0).collect();
                let (Some(&a), Some(&b)) = (xs.first(), xs.last()) else { continue };
                rows += 1;
                wsum += (b - a + 1) as u32;
                for x in a..=b {
                    g += grains[y * w + x];
                    vs += speed[y * w + x];
                    let Some(vi) = vc(x, y) else { continue };
                    if (v.flags[vi] >> 8) & 63 != 0 {
                        gd += 1;
                    } else if v.liquid_drawn(vi, bg) {
                        ld += 1;
                    }
                }
            }
            let r = f64::from(rows.max(1));
            let ws = f64::from(wsum.max(1));
            [f64::from(g) / r, f64::from(wsum) / r, f64::from(gd) / ws, f64::from(ld) / ws, f64::from(vs) / f64::from(g.max(1))]
        };
        let shaft = || -> f64 {
            let lum = |x: usize, y: usize| -> Option<f64> {
                let vi = vc(x, y)?;
                ((v.flags[vi] >> 8) & 63 == 0 && v.liquid_drawn(vi, bg)).then(|| {
                    let p = v.img[vi];
                    f64::from((p & 255) + ((p >> 8) & 255) + ((p >> 16) & 255))
                })
            };
            let mid = w / 2;
            let (mut a, mut na, mut b, mut nb) = (0f64, 0u32, 0f64, 0u32);
            for y in WATER_BAND.0..WATER_BAND.1 {
                for x in mid - SHAFT_HALF..=mid + SHAFT_HALF {
                    if let Some(l) = lum(x, y) {
                        a += l;
                        na += 1;
                    }
                }
                for x in (mid - SHAFT_OFF - 8..=mid - SHAFT_OFF).chain(mid + SHAFT_OFF..=mid + SHAFT_OFF + 8) {
                    if let Some(l) = lum(x, y) {
                        b += l;
                        nb += 1;
                    }
                }
            }
            if na == 0 || nb == 0 { 0.0 } else { a / f64::from(na) - b / f64::from(nb) }
        };
        let sh = if t <= pour_s { shaft() } else { 0.0 };
        let (ab, wb) = if t <= pour_s { (band(AIR_BAND), band(WATER_BAND)) } else { ([0.0; 5], [0.0; 5]) };
        let books = i128::from(nw) * (1i128 << 23) + i128::from(units) - i128::from(ns) * i128::from(each);
        books_ok &= *books0.get_or_insert(books) == books;
        if t > pour_s + 0.5 {
            sand_ok &= *sand_after.get_or_insert(ns) == ns;
        }
        let row = format!(
            "{t:.2},{ns},{nw},{pile_px},{pile_g},{pile_free},{pile_drawn},{pile_drawn_near},{pile_drawn_deep},{pile_bg},{grain_other},{out_n},{:.3},{:.3},{books},{:.2},{:.2},{:.3},{:.3},{:.3},{:.2},{:.2},{:.3},{:.3},{:.3},{sh:.1}",
            out_s / f64::from(out_n.max(1)),
            pile_s / f64::from(pile_g.max(1)),
            ab[0],
            ab[1],
            ab[2],
            ab[3],
            ab[4],
            wb[0],
            wb[1],
            wb[2],
            wb[3],
            wb[4],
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
    println!(
        "  t_s,sand_n,water_n,pile_px,pile_grains,pile_free_water,pile_water_drawn,pile_water_drawn_near_particle,pile_water_drawn_deep,pile_bg,grain_px_drawn_other,outside_grains,outside_mean_s,pile_mean_s,balance_less_spawned"
    );
    println!("  {last}");
    println!("  water books {}, sand count after the pour {}", if books_ok { "exact" } else { "CHANGED" }, if sand_ok { "constant" } else { "CHANGED" });
    if books_ok && sand_ok { Ok(()) } else { Err("sandflecks: books changed".into()) }
}
