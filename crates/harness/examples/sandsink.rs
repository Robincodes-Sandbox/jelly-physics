//! `cargo run --release -p jp-harness --features gpu --example sandsink`: sand poured through standing water on the live
//! GPU path at the sandbox's 1.5 cm (pixel-game-4#194). A tank 120 px wide with water 40 px deep settles for 1 s, the
//! tap pours dry sand from 60 px over the water for 2 s, then 8 s. Every tick to `target/sandsink/pour.csv`: the sand
//! under water (below the top of the water in its 2 px column), its mean saturation S (held over porosity x U) and the
//! share at S >= 0.95, and liquid particles x U plus the units held, which must not change. Non-zero unless the mean S
//! of the sand under water reaches 0.95 within 2 s of the pour's end and stays there, and the balance is exact
//! throughout. Water comes in whole particles, so a column's grains can be short by up to one: the mean, not every
//! grain, is the measure.
//! Stills to `~/Movies/jelly-wetting/after/`.
//!
//! `-- wet`: the water-content control (pixel-game-4#153). No water; the sand is poured at S 0.7 into the dry tank,
//! and every tick the units held must be exactly the sand's count x floor(0.7 x porosity x U), as pour.wgsl spawns.
use jp_gpu::{Input, Live};
use jp_harness::media;
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);
const VMAX_STOP_M_S: f32 = 50.0;
const SETTLE_S: f32 = 1.0;
const POUR_S: f32 = 2.0;
const RUN_S: f32 = 10.0;
/// The tap: a row every (tick rate / this)th tick, as darcy's pour.
const POUR_ROWS_PER_S: u32 = 20;
/// How soon after the pour the sand under water must be saturated.
const WITHIN_S: f32 = 2.0;

fn wall(live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    live.set_ground(x0, y0, w, h, &vec![ROCK; w * h]);
}

fn main() -> Result<(), String> {
    let wet = std::env::args().nth(1).is_some_and(|a| a == "wet");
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
    wall(&mut live, 100, floor, 104, floor + 160);
    wall(&mut live, 224, floor, 228, floor + 160);
    if wet {
        live.set_spawn_saturation(0.7);
    } else {
        live.place(x0, floor, x1, floor + depth, water.0);
    }
    let each = (0.7f32 * porosity * (1u32 << 23) as f32).floor().min((porosity * (1u32 << 23) as f32).floor()) as u64;
    let mut wet_ok = true;
    let idle = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, aim_rad: 0.0, pressure_pa: 0.0 };
    for _ in 0..(SETTLE_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
    }
    let rows = jp_gpu::Rows { x: (x0 + x1 - 40) / 2, y: floor + depth + 60, width: 40, rows_per_s: 1.5 * hz as f32 };
    let pouring = Input { pour: true, rows: Some(rows), material: sand.0, ..idle };
    let out = Path::new("target/sandsink");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let movies = match std::env::var_os("JELLY_STILLS") {
        Some(d) => d.into(),
        None => Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join("Movies/jelly-wetting/after"),
    };
    std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
    let mut csv = String::from("t_s,water_n,sand_n,under_n,mean_s,saturated_share,balance\n");
    let mut last = (0.0, 0.0);
    let mut stripes = jp_harness::stripes::Stripes::default();
    let (mut all0, mut mass_ok, mut since) = (None, true, None::<f32>);
    let every = (hz / POUR_ROWS_PER_S).max(1);
    for k in 1..=(RUN_S * hz as f32) as u32 {
        let t = k as f32 * dt;
        live.tick(dt, if t <= POUR_S && k % every == 0 { pouring } else { idle })?;
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite()) || p[2].hypot(p[3]) > VMAX_STOP_M_S) {
            return Err(format!("runaway or substep guard at {t}s"));
        }
        let mut top: BTreeMap<i32, i32> = BTreeMap::new();
        let (mut nw, mut ns, mut units) = (0u64, 0u32, 0u64);
        for (&([x, y, _, _], m), &(_, w)) in q.iter().zip(&st) {
            units += u64::from(w & 0x00ff_ffff) * u64::from(w >> 24 == 1);
            if m == water.0 {
                nw += 1;
                let e = top.entry(((x / s).floor() as i32).div_euclid(2)).or_insert(i32::MIN);
                *e = (*e).max((y / s).floor() as i32);
            }
        }
        let (mut under, mut sum, mut sat) = (0u32, 0f64, 0u32);
        let mut band = Vec::new();
        for (&([x, y, _, _], m), &(_, w)) in q.iter().zip(&st) {
            if m != sand.0 {
                continue;
            }
            ns += 1;
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            if top.get(&px.div_euclid(2)).is_some_and(|&t| py < t) {
                let sv = f64::from(w & 0x00ff_ffff) * f64::from(u8::from(w >> 24 == 1)) / cap;
                under += 1;
                sum += sv;
                sat += u32::from(sv >= 0.95);
                band.push((px, py, sv));
            }
        }
        let all = nw * (1 << 23) + units;
        if wet {
            wet_ok &= units == u64::from(ns) * each;
            if k == (RUN_S * hz as f32) as u32 {
                let (cw, ch, rgba) = live.capture()?;
                media::png(&movies.join("sandsink-wet-10s.png"), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
                println!("sandsink wet: {ns} grains at S 0.7, held {units} units, {} each: {}", each, if wet_ok { "exact" } else { "WRONG" });
                return if wet_ok { Ok(()) } else { Err("sandsink wet failed".into()) };
            }
            continue;
        }
        if *all0.get_or_insert(all) != all {
            mass_ok = false;
        }
        let share = f64::from(sat) / f64::from(under.max(1));
        let mean = sum / f64::from(under.max(1));
        let _ = writeln!(csv, "{t:.4},{nw},{ns},{under},{mean:.4},{share:.4},{all}");
        last = (mean, share);
        stripes = jp_harness::stripes::stripes(band);
        if t > POUR_S && under > 0 {
            // From the last time it came up to 0.95: the grains still falling in when the pour stops land dry.
            match (since, mean >= 0.95) {
                (None, true) => since = Some(t),
                (Some(_), false) => since = None,
                _ => {}
            }
        }
        if k == (POUR_S * hz as f32) as u32 || k == (RUN_S * hz as f32) as u32 {
            let (cw, ch, rgba) = live.capture()?;
            media::png(&movies.join(format!("sandsink-{}s.png", k / hz)), &jp_render::Image { w: cw as usize, h: ch as usize, rgba }, 1)?;
        }
    }
    std::fs::write(out.join("pour.csv"), csv).map_err(|e| e.to_string())?;
    let after = since.map(|t| t - POUR_S);
    println!(
        "sandsink: mean S of the sand under water at 0.95 {} after the pour and from then on; end mean S {:.3}, share at S >= 0.95 {:.3}; mass {}",
        after.map_or("never".into(), |a| format!("{a:.2} s")),
        last.0,
        last.1,
        if mass_ok { "exact" } else { "CHANGED" }
    );
    println!("  sand under water at the end: {stripes}");
    if mass_ok && after.is_some_and(|a| a <= WITHIN_S) { Ok(()) } else { Err("sandsink failed".into()) }
}
