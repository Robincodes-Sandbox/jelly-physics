//! A flats case (ADR 0059) on the live GPU path: `k` flats as the viewer runs them (`?flats=k`), at its canvas with
//! the 3D look on, the island or a bare floor in each flat. Pours are the viewer's nozzle aimed at a flat; a fill is a
//! rect of a flat's own pixels, laid with the start or placed later, an erase one taken out later. Every sample reads
//! the particles and the look's surface words back for the measures (`flats_measure.rs`) and keeps two frames: the 3D
//! look and the same moment as flat cards. The last sample also times the picture's passes and the crossing.
//!
//! The live path is deterministic per device only and not run to run (ADR 0011), so the hash is of the last read-back
//! and identifies nothing. Flats cases take the GPU one at a time. The camera's drift restarts at each sample, where the
//! cards are drawn, so it stays near its rest pose: frames compare across samples, pours land where they are aimed.

use super::Case;
use super::flats_measure::{self as fm, Filter, Frame, Sample};
use super::run::{CaseRun, always, judge};
use super::solver_log;
use crate::flats;
use crate::scenes::{self, SceneId, WALL};
use jp_gpu::{Input, Live};
use jp_render::Image;
use jp_sim::{Command, PixelRect, Sim};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// The viewer's canvas.
const CANVAS: (u32, u32) = (1225, 672);
/// Room for poured particles past the start's.
const EXTRA: u32 = 400_000;
/// Far past anything a few metres of fall or a nozzle gives: the run stops there rather than risk a hung GPU job
/// (`docs/learnings/gpu-hangs.md`).
const VMAX_STOP: f32 = 60.0;
/// Frames are kept at this fraction of the canvas.
const SHRINK: usize = 2;
/// The nozzle's height, a share of the frame from its bottom, and its width in world pixels, where an action names
/// none: about where `flatsprobe` pours.
const POUR_Y: f32 = 0.7;
const POUR_W: u32 = 40;

/// The series every flats case records, before its own.
pub const DEFAULT: &[(&str, &str)] =
    &[("ms_tick", "ms"), ("substeps", ""), ("guard", ""), ("particles", ""), ("vmax", "m/s"), ("non_finite", ""), ("matter", "front px")];

pub(super) static GPU: Mutex<()> = Mutex::new(());

struct Pour {
    from: u64,
    to: u64,
    flat: u32,
    x: f32,
    y: f32,
    width: u32,
    material: u16,
    aim_rad: f32,
    pressure_pa: f32,
}

/// A later fill: its tick, world rect and material; no material takes out what is there.
struct Place(u64, [i32; 4], Option<u16>);

/// Pours, fills with the start and later fills and erasures.
type Plan = (Vec<Pour>, Vec<Command>, Vec<Place>);

/// The actions as a plan.
fn plan(case: &Case, sim: &Sim, k: u32, d: i32) -> Result<Plan, String> {
    let hz = f64::from(sim.settings.tick_hz);
    let (mut pours, mut start, mut later) = (vec![], vec![], vec![]);
    let id = |n: &str| sim.table.id(n).map(|m| m.0).ok_or(format!("{}: no material {n}", case.id));
    for a in &case.actions {
        let f = a.flat.unwrap_or(0).min(k - 1);
        let tick = (a.at * hz).round() as u64;
        if let Some(n) = &a.pour {
            let to = tick + (a.for_s.unwrap_or(1.0) * hz).round() as u64;
            let (x, y) = (a.x.unwrap_or(0.5), a.y.unwrap_or(POUR_Y));
            let (aim_rad, pressure_pa) = (a.aim_deg.unwrap_or(0.0).to_radians(), a.pressure_pa.unwrap_or(0.0));
            pours.push(Pour { from: tick, to, flat: f, x, y, width: a.width.unwrap_or(POUR_W), material: id(n)?, aim_rad, pressure_pa });
        } else if a.fill.is_some() || a.erase {
            let [x0, y0, x1, y1] = a.rect.ok_or(format!("{}: fill and erase need rect", case.id))?;
            let up = f as i32 * flats::STRIDE * d;
            let r = [(x0 + WALL) * d, (y0 + WALL) * d + up, (x1 + WALL) * d, (y1 + WALL) * d + up];
            match &a.fill {
                Some(n) if tick == 0 => {
                    let material = sim.table.id(n).ok_or(format!("{}: no material {n}", case.id))?;
                    start.push(Command::Fill { material, rect: PixelRect { x0: r[0], y0: r[1], x1: r[2], y1: r[3] } });
                }
                Some(n) => later.push(Place(tick, r, Some(id(n)?))),
                None => later.push(Place(tick.max(1), r, None)),
            }
        } else {
            return Err(format!("{}: a flats case takes pour, fill and erase actions only", case.id));
        }
    }
    Ok((pours, start, later))
}

/// A frame at 1 / SHRINK of its size, each pixel the mean of the block under it.
pub(super) fn shrink(w: u32, h: u32, rgba: &[u8]) -> Image {
    let (w, h) = (w as usize, h as usize);
    let (ow, oh) = (w / SHRINK, h / SHRINK);
    let mut out = Image::new(ow.max(1), oh.max(1));
    for y in 0..oh {
        for x in 0..ow {
            for c in 0..4 {
                let mut sum = 0u32;
                for dy in 0..SHRINK {
                    for dx in 0..SHRINK {
                        sum += u32::from(rgba.get(((y * SHRINK + dy) * w + x * SHRINK + dx) * 4 + c).copied().unwrap_or(0));
                    }
                }
                out.rgba[(y * ow + x) * 4 + c] = (sum / (SHRINK * SHRINK) as u32) as u8;
            }
        }
    }
    out
}

/// FNV-1a over the particles read back: tells one run's films from another's, nothing more.
fn hash(parts: &[([f32; 4], u16)]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (p, m) in parts {
        for w in p.iter().map(|v| v.to_bits()).chain([u32::from(*m)]) {
            h = (h ^ u64::from(w)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// The picture's passes and the crossing timed on the GPU, for the last sample: the crossing runs twice to be timed.
fn costs(live: &Live) -> Result<Vec<(String, f64)>, String> {
    let mut out = Vec::new();
    for (i, (name, ms, _)) in live.profile_view()?.into_iter().enumerate() {
        out.push((if i == 0 { "view_ms".into() } else { format!("view_ms:{name}") }, ms));
    }
    if let Some((_, ms, _)) = live.profile_cross()?.into_iter().next() {
        out.push(("cross_ms".into(), ms));
    }
    if let Some((_, ms, _)) = live.matter.profile_sleep()?.into_iter().next() {
        out.push(("sleep_ms".into(), ms));
    }
    Ok(out)
}

pub fn run(case: &Case) -> Result<CaseRun, String> {
    let _gpu = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    let k = case.flats.unwrap_or(1).clamp(1, flats::MAX);
    let (table, mut settings) = case.data()?;
    // Settle mode (ADR 0116) is the game's choice to bring matter to rest: a case measures the sim unless it asks.
    settings.settle_mode.enabled &= case.set.contains_key("settle_mode.enabled");
    let hz = settings.tick_hz;
    let sc = scenes::build(SceneId::Sandbox, &table, &settings);
    let d = scenes::sandbox_density(settings.pixel_size_m);
    let (mut start, view) = match case.setup.as_str() {
        "island" => flats::island(k, d, &table, &sc),
        "floor" => flats::floor(k, d, case.sea_px, case.world, &table, &sc)?,
        o => return Err(format!("{}: no flats setup {o}", case.id)),
    };
    // A lid over every flat's box, `lid = true`: a surge's spray stays in the box rather than leaving the world over its
    // walls, so mass is judged on what the mechanism under test moves.
    if case.lid {
        let rock = table.id("rock").ok_or("no rock")?;
        for f in 0..k as i32 {
            let up = f * flats::STRIDE * d;
            let (y0, y1) = ((WALL + scenes::SANDBOX_H) * d + up, (2 * WALL + scenes::SANDBOX_H) * d + up);
            start.push(Command::Fill { material: rock, rect: PixelRect { x0: 0, y0, x1: (scenes::SANDBOX_W + 2 * WALL) * d, y1 } });
        }
    }
    let max_sub = settings.matter.max_substeps;
    let mut sim = Sim::new(table, settings, 0x5eed);
    let (pours, fills, later) = plan(case, &sim, k, d)?;
    start.extend(fills);
    sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, EXTRA)?;
    let mut look = crate::look::gpu_look(&sim, view);
    flats::look(&mut look, k, d, sc.view);
    if case.setup == "floor" {
        let l = ((WALL + case.sea_px) * d) as f32;
        look.flat_level = [l, l];
    }
    live.show(&look);
    if let Some(e) = live.failed() {
        return Err(format!("{}: {e}", case.id));
    }
    live.set_crossing(case.cross);
    live.set_depth_look(case.depth_look);
    let provenance = case.series.iter().any(|sp| sp.measure.starts_with(fm::LOOK));
    live.set_provenance(provenance);
    let names: Vec<&str> = case.series.iter().map(|sp| sp.measure.as_str()).collect();
    let sleep_read = names.iter().any(|n| fm::SLEEP.contains(n));
    let bean_read = names.iter().any(|n| fm::BEANS.contains(n));

    let filters: Vec<Filter> = case
        .series
        .iter()
        .map(|sp| {
            let known = fm::NAMES.iter().any(|n| n.0 == sp.measure) || sp.measure.starts_with("view_ms:") || fm::image_unit(&sp.measure).is_some();
            if !known || sp.body.is_some() {
                return Err(format!("{}: no flats measure {}{}", case.id, sp.measure, if sp.body.is_some() { " with a body" } else { "" }));
            }
            let material = match &sp.material {
                Some(n) => Some(sim.table.id(n).ok_or(format!("{}: no material {n}", case.id))?.0),
                None => None,
            };
            Ok(Filter { material, flat: sp.flat.map(|f| f.min(k - 1)), region: sp.region })
        })
        .collect::<Result<_, String>>()?;
    let mut series: Vec<(String, &'static str, Vec<f64>)> = DEFAULT.iter().map(|(n, u)| (n.to_string(), *u, vec![])).collect();
    for sp in &case.series {
        series.push((sp.name.clone(), fm::image_unit(&sp.measure).unwrap_or_else(|| fm::unit(&sp.measure)), vec![]));
    }
    let mut out = CaseRun {
        case: case.clone(),
        t: vec![],
        series,
        look: vec![],
        speed: vec![],
        heat: vec![],
        judged: vec![],
        hash: 0,
        ms_tick: 0.0,
        work: 0.0,
        raw: None,
        columns: None,
    };

    let water = sim.table.id("water").map_or(0, |m| m.0);
    let dt = 1.0 / hz as f32;
    let ticks = (case.seconds * f64::from(hz)).round() as u64;
    let every = ((f64::from(hz) / case.sample_hz).round() as u64).max(1);
    // For diagnosis (bug 28): the pressure solve's events since the last sample, to stderr.
    let solver = std::env::var("SOLVER").ok();
    let vmax_stop = case.vmax_stop.unwrap_or(VMAX_STOP);
    let (mut sub, mut guard, mut n, mut work, mut vpeak) = (0u32, 0u32, 0u32, 0.0f64, 0.0f32);
    let (mut ms_all, mut since) = (0.0f64, Instant::now());
    for tick in 0..=ticks {
        let mut stop = false;
        if tick > 0 {
            let at = tick - 1;
            for p in later.iter().filter(|p| p.0 == at) {
                match p.2 {
                    Some(m) => live.place(p.1[0], p.1[1], p.1[2], p.1[3], m),
                    None => live.erase(p.1[0], p.1[1], p.1[2], p.1[3]),
                }
            }
            let inp = match pours.iter().find(|p| (p.from..p.to).contains(&at)) {
                Some(p) => {
                    live.set_flat(p.flat);
                    let inp = flats::nozzle(CANVAS, [p.x, p.y], p.width, p.material, &look);
                    Input { aim_rad: p.aim_rad, pressure_pa: p.pressure_pa, ..inp }
                }
                None => Input::default(),
            };
            live.tick(dt, inp)?;
            sub = sub.max(live.substeps);
            guard += u32::from(live.substeps >= max_sub);
            work += f64::from(live.particles()) * f64::from(live.substeps);
            n += 1;
            // The fastest since the last sample, as substeps are: a splash between samples is still seen.
            vpeak = if live.vmax.is_finite() { vpeak.max(live.vmax) } else { f32::NAN };
            stop = !live.vmax.is_finite() || live.vmax > vmax_stop;
        }
        if tick % every != 0 && !stop {
            continue;
        }
        live.wait()?;
        if let Some(path) = &solver {
            solver_log::log(&live, path, tick as f64 / f64::from(hz), sub)?;
        }
        let interval = since.elapsed().as_secs_f64() * 1e3;
        ms_all += interval;
        // The cards first and the 3D look last, so the surface words read are the 3D look's.
        let cards = if case.depth_look {
            live.set_depth_look(false);
            live.set_hiding(false);
            let c = live.capture()?;
            live.set_depth_look(true);
            live.set_hiding(true);
            Some(c)
        } else {
            None
        };
        let (fw, fh, rgba) = live.capture()?;
        let surf = if case.depth_look { live.surfaces()? } else { Vec::new() };
        let parts = live.read_particles_of()?;
        let held: Vec<u32> = live.read_heat()?.into_iter().map(|s| s.1).collect();
        let (asleep, rest_cells) = if sleep_read { (live.read_asleep()?, live.matter.sleep_reading()?.cells) } else { (Vec::new(), 0) };
        let beans = if bean_read { live.read_beans()? } else { Vec::new() };
        let last = tick == ticks || stop;
        let cost = if last { costs(&live)? } else { Vec::new() };
        out.t.push(tick as f64 / f64::from(hz));
        let s = Sample {
            flats: k,
            cols: look.w,
            stride: flats::STRIDE * d,
            origin: [view.x0, view.y0],
            pixel_m: sim.settings.pixel_size_m,
            spacing_m: live.flat_spacing_m(),
            parts: &parts,
            surf: &surf,
            slopes: &look.slopes,
            water,
            held: &held,
            vmax: live.vmax,
            substeps: sub,
            costs: &cost,
            asleep: &asleep,
            rest_cells,
            beans: &beans,
            band_top_m: live.matter.band_top_m(),
        };
        let words = if provenance { Some(live.provenance()?.2) } else { None };
        let frame = Frame { w: fw, h: fh, rgba: &rgba, prov: words.as_deref() };
        let all = Filter::default();
        let defaults = [
            interval / f64::from(n.max(1)),
            f64::from(sub),
            f64::from(guard),
            parts.len() as f64,
            f64::from(vpeak),
            fm::take("non_finite", &s, &all)?,
            fm::take("matter", &s, &all)?,
        ];
        for (i, v) in defaults.into_iter().enumerate() {
            out.series[i].2.push(v);
        }
        for (i, sp) in case.series.iter().enumerate() {
            let mut v = match fm::image(&sp.measure, &frame) {
                Some(r) => r,
                None => fm::take(&sp.measure, &s, &filters[i]),
            }
            .map_err(|e| format!("{}: {}: {e}", case.id, sp.name))?;
            if let Some(other) = &sp.minus {
                let o =
                    out.series.iter().find(|x| &x.0 == other).and_then(|x| x.2.last()).ok_or(format!("{}: minus {other}: no such earlier series", case.id))?;
                v -= o;
            }
            out.series[DEFAULT.len() + i].2.push(v);
        }
        // A case judging the image films what its measures blame in place of the cards.
        let blamed = if provenance { Some(fm::blame(&names, &frame)?) } else { None };
        if last {
            out.columns = Some(fm::columns_csv(&s));
        }
        if let (true, Some(w)) = (last, &words) {
            out.raw = Some(crate::flatlook::raw_frame(fw, fh, &rgba, w));
        }
        out.look.push(shrink(fw, fh, &rgba));
        let (cw, ch, crgba) = match blamed {
            Some(b) => (fw, fh, b),
            None => cards.unwrap_or((fw, fh, rgba)),
        };
        out.speed.push(shrink(cw, ch, &crgba));
        out.heat.push(None);
        out.hash = hash(&parts);
        (sub, guard, n, vpeak) = (0, 0, 0, 0.0);
        since = Instant::now();
        if stop {
            break;
        }
    }
    out.ms_tick = ms_all / ticks.max(1) as f64;
    out.work = work / ticks.max(1) as f64;
    let guards = [
        always("non_finite", "max", [0.0, 0.0], "speed", "a non-finite particle poisons the grid; never handed to the GPU"),
        always(
            "vmax",
            "max",
            [0.0, f64::from(vmax_stop)],
            "speed",
            "speeds far past physical are a blow-up, and a GPU job running away freezes the machine (docs/learnings/gpu-hangs.md); the run stops there",
        ),
    ];
    judge(&mut out, &guards)?;
    Ok(out)
}
