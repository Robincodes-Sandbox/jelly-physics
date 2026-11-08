//! A coupled case (pixel-game-4#240): bodies and matter on the live GPU path as the viewer runs them, the CPU's rigid
//! step taking the grains' push each tick (`jp_scene::bodies::Coupling`) and stamping the bodies into the grid. The
//! batch GPU path (`run.rs`) runs no coupling, so a body there falls through the matter as if it were not there.
//!
//! The case's walls are the sim's ground. A `fill` is loose matter placed on the GPU at its tick; a `body` is made on
//! the CPU at its tick and stamped with the next. Only body measures are taken: the CPU's particles are not the GPU's.
//! The live path is deterministic per device only (ADR 0011), so the hash identifies nothing.

use super::Case;
use super::flats::{GPU, shrink};
use super::measure::{self, Filter, Points, Tracker};
use super::run::{CaseRun, always, judge};
use crate::bodies::Coupling;
use crate::scenes::WALL;
use jp_gpu::{Input, Live};
use jp_render::View;
use jp_sim::{Command, PixelRect, Sim};
use std::sync::PoisonError;
use std::time::Instant;

/// The viewer's canvas.
const CANVAS: (u32, u32) = (1225, 672);
/// Room for placed particles.
const EXTRA: u32 = 400_000;
/// Far past anything a body sinking or a few metres of fall gives: the run stops there (`docs/learnings/gpu-hangs.md`).
const VMAX_STOP: f32 = 60.0;

/// The series every coupled case records, before its own.
pub const DEFAULT: &[(&str, &str)] = &[("ms_tick", "ms"), ("substeps", ""), ("guard", ""), ("particles", ""), ("vmax", "m/s")];

fn none() -> Points {
    Points { x: vec![], y: vec![], vx: vec![], vy: vec![], material: vec![], mass_kg: vec![], enthalpy: vec![], dilation: vec![], id: vec![], particles: 0 }
}

pub fn run(case: &Case) -> Result<CaseRun, String> {
    let _gpu = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    let (table, settings) = case.data()?;
    let hz = settings.tick_hz;
    let max_sub = settings.matter.max_substeps;
    let commands = case.commands(&table, hz)?;
    // `Case::commands` lays the walls first: three, and the lid.
    let walls = if case.lid { 4 } else { 3 };
    let mut sim = Sim::new(table, settings, 0x5eed);
    sim.settings.settle.enabled = false;
    let start: Vec<Command> = commands.iter().take(walls).map(|c| c.command.clone()).collect();
    let mut fills: Vec<(u64, PixelRect, u16)> = vec![];
    let mut bodies: Vec<(u64, Command)> = vec![];
    for c in commands.iter().skip(walls) {
        match &c.command {
            Command::Fill { material, rect } => fills.push((c.tick, *rect, material.0)),
            Command::Body { .. } => bodies.push((c.tick, c.command.clone())),
            _ => return Err(format!("{}: a coupled case takes fill and body actions only", case.id)),
        }
    }
    sim.advance_with(&start, |_, _, _, _| Ok::<_, String>(Default::default()))?;
    let [w, h] = case.world;
    let view = View { x0: 0, y0: 0, w: (w + 2 * WALL) as usize, h: (h + WALL + if case.lid { WALL } else { 0 }) as usize };
    let mut live = Live::headless(CANVAS.0, CANVAS.1, &sim.world, &sim.table, &sim.settings, EXTRA)?;
    live.show(&crate::look::gpu_look(&sim, view));
    if let Some(e) = live.failed() {
        return Err(format!("{}: {e}", case.id));
    }
    let filters: Vec<Filter> = case
        .series
        .iter()
        .map(|sp| match sp.measure.starts_with("body_") {
            true => Ok(Filter { material: None, region: None, body: sp.body }),
            false => Err(format!("{}: a coupled case takes body measures only, not {}", case.id, sp.measure)),
        })
        .collect::<Result<_, String>>()?;
    let mut series: Vec<(String, &'static str, Vec<f64>)> = DEFAULT.iter().map(|(n, u)| (n.to_string(), *u, vec![])).collect();
    series.extend(case.series.iter().map(|sp| (sp.name.clone(), measure::unit(&sp.measure), vec![])));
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
    let dt = 1.0 / hz as f32;
    let ticks = (case.seconds * f64::from(hz)).round() as u64;
    let every = ((f64::from(hz) / case.sample_hz).round() as u64).max(1);
    let window = (case.sample_hz.round() as usize).max(1);
    let (pts, tr) = (none(), Tracker::default());
    let mut coupling = Coupling::default();
    let (mut sub, mut guard, mut n, mut work, mut vpeak) = (0u32, 0u32, 0u32, 0.0f64, 0.0f32);
    let (mut ms_all, mut since) = (0.0f64, Instant::now());
    for tick in 0..=ticks {
        let mut stop = false;
        if tick > 0 {
            let at = tick - 1;
            for (_, r, m) in fills.iter().filter(|f| f.0 == at) {
                live.place(r.x0, r.y0, r.x1, r.y1, *m);
            }
            let made: Vec<Command> = bodies.iter().filter(|b| b.0 == at).map(|b| b.1.clone()).collect();
            if !made.is_empty() {
                sim.advance_with(&made, |_, _, _, _| Ok::<_, String>(Default::default()))?;
            }
            coupling.tick(&mut sim, &mut live, dt);
            live.tick(dt, Input::default())?;
            live.wait()?;
            sub = sub.max(live.substeps);
            guard += u32::from(live.substeps >= max_sub);
            work += f64::from(live.particles()) * f64::from(live.substeps);
            n += 1;
            vpeak = if live.vmax.is_finite() { vpeak.max(live.vmax) } else { f32::NAN };
            stop = !live.vmax.is_finite() || live.vmax > VMAX_STOP;
        }
        if tick % every != 0 && !stop {
            continue;
        }
        let interval = since.elapsed().as_secs_f64() * 1e3;
        ms_all += interval;
        out.t.push(tick as f64 / f64::from(hz));
        let defaults = [interval / f64::from(n.max(1)), f64::from(sub), f64::from(guard), f64::from(live.particles()), f64::from(vpeak)];
        for (i, v) in defaults.into_iter().enumerate() {
            out.series[i].2.push(v);
        }
        for (i, sp) in case.series.iter().enumerate() {
            let mut v = measure::take(&sp.measure, &sim, &pts, &filters[i], &tr, window).map_err(|e| format!("{}: {e}", case.id))?;
            if let Some(other) = &sp.minus {
                let o =
                    out.series.iter().find(|x| &x.0 == other).and_then(|x| x.2.last()).ok_or(format!("{}: minus {other}: no such earlier series", case.id))?;
                v -= o;
            }
            out.series[DEFAULT.len() + i].2.push(v);
        }
        let (fw, fh, rgba) = live.capture()?;
        let frame = shrink(fw, fh, &rgba);
        out.speed.push(frame.clone());
        out.look.push(frame);
        out.heat.push(None);
        (sub, guard, n, vpeak) = (0, 0, 0, 0.0);
        since = Instant::now();
        if stop {
            break;
        }
    }
    out.hash = sim.hash();
    out.ms_tick = ms_all / ticks.max(1) as f64;
    out.work = work / ticks.max(1) as f64;
    let guards = [always(
        "vmax",
        "max",
        [0.0, f64::from(VMAX_STOP)],
        "speed",
        "speeds far past physical are a blow-up, and a GPU job running away freezes the machine (docs/learnings/gpu-hangs.md); the run stops there",
    )];
    judge(&mut out, &guards)?;
    Ok(out)
}
