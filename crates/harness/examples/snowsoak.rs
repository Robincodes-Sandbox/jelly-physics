//! `cargo run --release -p jp-harness --features gpu --example snowsoak [liquid ...]`: a liquid poured on snow soaks in
//! and leaves some of itself behind (pixel-game-4#193 M2, docs/adr/draft-mixture.md). On the live GPU path at 1.5 cm,
//! for water and orange juice (or those named): a snow bed 60 px deep and 80 px wide settles for 1 s, then 6 px of the
//! liquid is laid on it, once, and 10 s run. Every tick the liquid's mass, free particles x U plus the units held under
//! its slot byte, must not change, and no grain may hold another liquid. Printed: the top rows' mean S over time (the
//! fill at once), and at 10 s the depth reached, the share of grains it has passed at S >= theta_r / theta_s (what the
//! liquid passing leaves behind), and the top rows' S against the pair's field capacity. The S profile by depth to
//! `target/snowsoak/<liquid>.csv`, and a still at 10 s to `~/Movies/jelly-wetting/mixture/snow-<liquid>-10s.png`.
use jp_gpu::{Input, Live};
use jp_harness::run::{commands_at, new_sim};
use jp_harness::scenes::SceneId;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const ROCK: Option<[u8; 3]> = Some([96, 92, 86]);
const SETTLE_S: f32 = 1.0;
const RUN_S: f32 = 10.0;
const BED_PX: i32 = 60;
const POUR_PX: i32 = 6;
/// Columns this close to a wall are left out of the profile.
const WALL_PX: i32 = 4;
/// Rows from the bed's top read as "the top".
const TOP_ROWS: i32 = 6;
/// Rows at the front's foot not yet counted as passed.
const FRONT_PX: i32 = 3;
/// Pixels a matter cell (settings.toml: tile_px 8, four by four cells).
const CELL_PX: i32 = 2;
/// The cropped still's enlargement over the picture.
const STILL_SCALE: usize = 2;
const U: f64 = (1u32 << 23) as f64;

fn wall(live: &mut Live, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    live.set_ground(x0, y0, w, h, &vec![ROCK; w * h]);
}

/// What one liquid did: whether its mass held, and the lines to print.
fn run(liquid: &str) -> Result<(bool, Vec<String>), String> {
    let (mut sim, sc) = new_sim(SceneId::Sandbox, 0.015)?;
    let snow = sim.table.id("snow").ok_or("no snow")?;
    let fluid = sim.table.id(liquid).ok_or("no such liquid")?;
    let sm = sim.table.get(snow).ok_or("no snow row")?.clone();
    let pore = sm.pore.ok_or("snow holds nothing")?;
    let lm = sim.table.get(fluid).ok_or("no liquid row")?;
    let reference = sim.table.get(sim.table.id(&sim.settings.pore.reference).ok_or("no reference")?).ok_or("no reference row")?;
    let pair = jp_materials::takes(&sm, lm, reference, &sim.settings).ok_or("snow does not take it")?;
    let cap = f64::from(pore.porosity) * U;
    sim.advance_with(&commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(1225, 672, &sim.world, &sim.table, &sim.settings, 400_000)?;
    live.dry_start();
    let slot = live.pore_fluids().iter().position(|&f| f == fluid.0).map_or(0, |i| i as u32 + 1);
    if slot == 0 {
        return Err(format!("{liquid} has no pore slot"));
    }
    let look = jp_harness::look::gpu_look(&sim, sc.view);
    live.show(&look);
    let s = sim.settings.pixel_size_m;
    let hz = sim.settings.tick_hz;
    let dt = 1.0 / hz as f32;
    let (x0, x1, floor) = (104, 184, 4);
    let wall_top = floor + BED_PX + POUR_PX + 30;
    wall(&mut live, 100, floor, x0, wall_top);
    wall(&mut live, x1, floor, x1 + 4, wall_top);
    live.place(x0, floor, x1, floor + BED_PX, snow.0);
    let idle = Input { x: 0.0, y: 0.0, pour: false, push: false, width_px: 0, rows: None, material: 0, aim_rad: 0.0, pressure_pa: 0.0 };
    for _ in 0..(SETTLE_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
    }
    let q = live.read_particles_of()?;
    let mut tops: BTreeMap<i32, i32> = BTreeMap::new();
    for &([x, y, _, _], m) in &q {
        if m == snow.0 {
            let e = tops.entry((x / s).floor() as i32).or_insert(i32::MIN);
            *e = (*e).max((y / s).floor() as i32);
        }
    }
    let mut t: Vec<i32> = tops.values().copied().collect();
    t.sort_unstable();
    let top = t.get(t.len() / 2).copied().unwrap_or(floor + BED_PX) + 1;
    live.place(x0, top, x1, top + POUR_PX, fluid.0);
    let (mut mass0, mut mass_ok, mut other_ok) = (None, true, true);
    let mut lines = Vec::new();
    let mut fill = String::new();
    let mut profile: BTreeMap<i32, (f64, u32)> = BTreeMap::new();
    let mut free_end = 0u64;
    for kk in 1..=(RUN_S * hz as f32) as u32 {
        live.tick(dt, idle)?;
        let q = live.read_particles_of()?;
        let st = live.read_heat()?;
        if live.substeps >= sim.settings.matter.max_substeps || q.iter().any(|(p, _)| p.iter().any(|v| !v.is_finite())) {
            return Err(format!("runaway or substep guard at tick {kk}"));
        }
        let (mut free, mut held) = (0u64, 0u64);
        let mut rows: BTreeMap<i32, (f64, u32)> = BTreeMap::new();
        for (&([x, y, _, _], m), &(_, w)) in q.iter().zip(&st) {
            if m == fluid.0 {
                free += 1;
            }
            if m != snow.0 {
                continue;
            }
            let units = u64::from(w & 0x00ff_ffff);
            if w >> 24 == slot {
                held += units;
            } else if w >> 24 != 0 {
                other_ok = false;
            }
            let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
            if px < x0 + WALL_PX || px >= x1 - WALL_PX || py >= top {
                continue;
            }
            let e = rows.entry(top - 1 - py).or_insert((0.0, 0));
            e.0 += if w >> 24 == slot { units as f64 / cap } else { 0.0 };
            e.1 += 1;
        }
        // Mass starts once the pour has all spawned (it lands over a tick or two).
        let mass = free * (1 << 23) + held;
        if kk > 4 && *mass0.get_or_insert(mass) != mass {
            mass_ok = false;
        }
        let top_s = |rows: &BTreeMap<i32, (f64, u32)>| {
            let (a, n) = rows.range(0..TOP_ROWS).fold((0.0, 0u32), |(a, n), (_, &(s, c))| (a + s, n + c));
            if n == 0 { 0.0 } else { a / f64::from(n) }
        };
        if [hz / 4, hz / 2, hz, 2 * hz, 5 * hz, 10 * hz].contains(&kk) {
            let _ = write!(fill, " {:.2} s {:.3},", kk as f32 * dt, top_s(&rows));
        }
        if kk == (RUN_S * hz as f32) as u32 {
            profile = rows;
            free_end = free;
            let movies = stills_dir("Movies/jelly-wetting/mixture")?;
            std::fs::create_dir_all(&movies).map_err(|e| e.to_string())?;
            let (cw, ch, rgba) = live.capture()?;
            let tag = liquid.replace(' ', "-");
            let full = jp_render::Image { w: cw as usize, h: ch as usize, rgba };
            // The tank, cropped from the picture (the view's world pixels fitted to the surface) and enlarged.
            let sx = full.w as f32 / look.w.max(1) as f32;
            let sy = full.h as f32 / look.h.max(1) as f32;
            let px = |x: i32| (((x - look.x0) as f32 * sx).round().max(0.0) as usize).min(full.w);
            let py = |y: i32| (((look.h as i32 - (y - look.y0)) as f32 * sy).round().max(0.0) as usize).min(full.h);
            let (cx0, cx1, cy0, cy1) = (px(92), px(x1 + 12), py(wall_top + 6), py(floor - 4));
            let (w, h) = (cx1.saturating_sub(cx0), cy1.saturating_sub(cy0));
            let mut rgba = Vec::with_capacity(4 * w * h);
            for y in cy0..cy1 {
                rgba.extend_from_slice(&full.rgba[4 * (y * full.w + cx0)..4 * (y * full.w + cx1)]);
            }
            let still = if w > 0 && h > 0 { jp_render::Image { w, h, rgba } } else { full };
            jp_harness::media::png(&movies.join(format!("snow-{tag}-10s.png")), &still, STILL_SCALE as u32)?;
        }
    }
    let out = Path::new("target/snowsoak");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut csv = String::from("depth_px,mean_s,grains\n");
    for (d, &(a, n)) in &profile {
        let _ = writeln!(csv, "{d},{:.4},{n}", a / f64::from(n.max(1)));
    }
    std::fs::write(out.join(format!("{}.csv", liquid.replace(' ', "-"))), csv).map_err(|e| e.to_string())?;
    let deepest = profile.iter().filter(|&(_, &(a, n))| a / f64::from(n.max(1)) > 1e-3).map(|(&d, _)| d).max().unwrap_or(-1);
    let floor_s = f64::from(pore.residual / pore.porosity);
    // Grains the liquid has passed: above the front's last FRONT_PX rows, where it is still arriving.
    let (mut left, mut passed, mut dry) = (0u32, 0u32, 0u32);
    let mut cells: BTreeMap<(i32, i32), (f64, u32)> = BTreeMap::new();
    let mut band = Vec::new();
    let mut dry_at: BTreeMap<i32, u32> = BTreeMap::new();
    let q = live.read_particles_of()?;
    let st = live.read_heat()?;
    for (&([x, y, _, _], m), &(_, w)) in q.iter().zip(&st) {
        let (px, py) = ((x / s).floor() as i32, (y / s).floor() as i32);
        if m != snow.0 || px < x0 + WALL_PX || px >= x1 - WALL_PX || py >= top || top - 1 - py > deepest {
            continue;
        }
        if top - 1 - py > deepest - FRONT_PX {
            continue;
        }
        passed += 1;
        let sv = if w >> 24 == slot { f64::from(w & 0x00ff_ffff) / cap } else { 0.0 };
        if sv >= floor_s {
            left += 1;
        }
        if sv == 0.0 {
            dry += 1;
            *dry_at.entry((deepest - FRONT_PX - (top - 1 - py)) / 10).or_insert(0) += 1;
        }
        band.push((px, py, sv));
        let e = cells.entry((px.div_euclid(CELL_PX), py.div_euclid(CELL_PX))).or_insert((0.0, 0));
        (e.0, e.1) = (e.0 + sv, e.1 + 1);
    }
    let cells_left = cells.values().filter(|&&(a, n)| a / f64::from(n) >= floor_s).count();
    let top_end = profile.range(0..TOP_ROWS).fold((0.0, 0u32), |(a, n), (_, &(s, c))| (a + s, n + c));
    lines.push(format!("  top {TOP_ROWS} rows' mean S:{}", fill.trim_end_matches(',')));
    lines.push(format!(
        "  at 10 s: reached {} px of {} (bed {BED_PX}); {left} of {passed} grains passed ({FRONT_PX} px above the front) at S >= theta_r/theta_s {floor_s:.3}, {dry} dry, {cells_left} of {} matter cells at that mean S; top rows S {:.3} (field capacity {:.3} as S {:.3}); {free_end} particles still free",
        deepest + 1,
        profile.keys().max().map_or(0, |d| d + 1),
        cells.len(),
        top_end.0 / f64::from(top_end.1.max(1)),
        pair.field_capacity,
        f64::from(pair.field_capacity / pore.porosity),
    ));
    lines.push(format!("  soaked band: {}", jp_harness::stripes::stripes(band)));
    let by: Vec<String> = dry_at.iter().map(|(d, n)| format!("{}-{} px {n}", 10 * d, 10 * d + 9)).collect();
    lines.push(format!("  dry grains by height over the band's foot: {}", by.join(", ")));
    lines.push(format!(
        "  mass {}, other liquids in snow {}; K {:.3e} m/s, psi_f {:.4} m",
        if mass_ok { "exact" } else { "CHANGED" },
        if other_ok { "none" } else { "SOME" },
        pair.k_sat_m_s,
        pair.suction_m
    ));
    Ok((mass_ok && other_ok, lines))
}

/// Where the stills go: `JELLY_STILLS` if set, else `~/<default>`.
fn stills_dir(default: &str) -> Result<std::path::PathBuf, String> {
    match std::env::var_os("JELLY_STILLS") {
        Some(d) => Ok(d.into()),
        None => Ok(Path::new(&std::env::var("HOME").map_err(|e| e.to_string())?).join(default)),
    }
}

fn main() -> Result<(), String> {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let pick = if names.is_empty() { vec!["water".to_string(), "orange juice".to_string()] } else { names };
    let mut ok = true;
    for liquid in &pick {
        println!("snowsoak: {liquid} on snow");
        let (good, lines) = run(liquid)?;
        ok &= good;
        for l in lines {
            println!("{l}");
        }
    }
    if ok { Ok(()) } else { Err("snowsoak: a liquid's mass changed, or snow held a liquid it was not given".into()) }
}
