//! Runs one case: every tick stepped and tracked, every sample recorded, a frame kept per sample in two views (the
//! look, and particles coloured by speed), then the expectations judged.

use super::air_look::Field;
use super::measure::{self, Filter, Tracker};
use super::{Case, Expect};
use crate::scenes::WALL;
use jp_render::{Image, View, render};
use jp_sim::Sim;

/// The series every case records, before its own.
pub const DEFAULT: &[(&str, &str)] = &[
    ("ms_tick", "ms"),
    ("us_pixel", "us"),
    ("work", "particle-substeps"),
    ("substeps", ""),
    ("pcg", ""),
    ("grid_cells", ""),
    ("guard", ""),
    ("particles", ""),
    ("settled", ""),
    ("awake", ""),
    ("mass_kg", "kg"),
    ("speed_mean", "m/s"),
    ("speed_max", "m/s"),
    ("moving", ""),
    ("flicker", ""),
    ("drift_px_s", "px/s"),
    ("bodies_awake", ""),
];

pub struct Judged {
    pub expect: Expect,
    pub value: f64,
    pub pass: bool,
}

pub struct CaseRun {
    pub case: Case,
    pub t: Vec<f64>,
    /// Name, unit, values per sample.
    pub series: Vec<(String, &'static str, Vec<f64>)>,
    pub look: Vec<Image>,
    pub speed: Vec<Image>,
    /// Per sample once anything is off the ambient (ADR 0045): each particle's x, y in pixels, temperature C and
    /// material, for drawing glow over `look`.
    pub heat: Vec<Option<HeatSample>>,
    pub judged: Vec<Judged>,
    pub hash: u64,
    pub ms_tick: f64,
    pub work: f64,
    /// A look case's last frame and its provenance (`flatlook::raw_frame`), for reading back pixel by pixel.
    pub raw: Option<Vec<u8>>,
    /// A flats case's columns at its last sample (`flats_measure::columns_csv`).
    pub columns: Option<String>,
}

impl CaseRun {
    pub fn pass(&self) -> bool {
        self.judged.iter().all(|j| j.pass)
    }
    pub fn col(&self, name: &str) -> Option<&[f64]> {
        self.series.iter().find(|s| s.0 == name).map(|s| s.2.as_slice())
    }
}

/// Speed on a log scale, 0.1 mm/s to 1 m/s: dark blue at rest, through cyan and yellow, to red and white.
fn ramp(v: f32) -> [u8; 3] {
    let t = ((v.max(1e-5).log10() + 4.0) / 4.0).clamp(0.0, 1.0);
    let stops: [[f32; 3]; 5] = [[10.0, 14.0, 60.0], [20.0, 140.0, 200.0], [230.0, 220.0, 60.0], [230.0, 60.0, 40.0], [255.0, 255.0, 255.0]];
    let f = t * 4.0;
    let i = (f.floor() as usize).min(3);
    let u = f - i as f32;
    let c = |j: usize| (stops[i][j] + (stops[i + 1][j] - stops[i][j]) * u) as u8;
    [c(0), c(1), c(2)]
}

#[derive(Clone, Debug)]
pub struct HeatSample {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub t_c: Vec<f32>,
    pub material: Vec<u16>,
}

fn heat_sample(sim: &Sim, pts: &measure::Points) -> Option<HeatSample> {
    if pts.enthalpy.iter().all(|&h| h == 0.0) {
        return None;
    }
    let t = |h: f32, m: u16| sim.table.get(jp_materials::MaterialId(m)).map_or(jp_materials::AMBIENT_C, |r| r.temperature_at(h));
    let t_c = pts.enthalpy.iter().zip(&pts.material).map(|(&h, &m)| t(h, m)).collect();
    Some(HeatSample { x: pts.x.clone(), y: pts.y.clone(), t_c, material: pts.material.clone() })
}

/// The look dimmed, with each particle's pixel coloured by its speed.
fn speed_view(look: &Image, sim: &Sim, view: View) -> Image {
    let mut img = Image { w: look.w, h: look.h, rgba: look.rgba.clone() };
    for px in img.rgba.as_chunks_mut::<4>().0 {
        let g = ((u16::from(px[0]) + u16::from(px[1]) + u16::from(px[2])) / 3 / 4) as u8;
        px[..3].copy_from_slice(&[g, g, g]);
    }
    let p = &sim.world.particles;
    let s = sim.settings.pixel_size_m;
    for k in 0..p.x_m.len() {
        let x = (p.x_m[k] / s).floor() as i32 - view.x0;
        let y = (p.y_m[k] / s).floor() as i32 - view.y0;
        if x >= 0 && y >= 0 && (x as usize) < view.w && (y as usize) < view.h {
            let i = ((view.h - 1 - y as usize) * view.w + x as usize) * 4;
            img.rgba[i..i + 3].copy_from_slice(&ramp(p.vx_m_s[k].hypot(p.vy_m_s[k])));
        }
    }
    img
}

fn reduce(e: &Expect, t: &[f64], v: &[f64], seconds: f64) -> f64 {
    let (from, to) = (e.from.unwrap_or(0.0), e.to.unwrap_or(seconds));
    let w: Vec<(f64, f64)> = t.iter().zip(v).filter(|(t, _)| **t >= from - 1e-9 && **t <= to + 1e-9).map(|(a, b)| (*a, *b)).collect();
    // `last` is the last sample as it stands, NaN included: a measure that has lost its subject at the end fails.
    // Elsewhere a NaN is a sample with nothing to measure (no heap before the pour, no body before its first tick).
    if e.reduce == "last" {
        return w.last().map_or(f64::NAN, |p| p.1);
    }
    let w: Vec<(f64, f64)> = w.into_iter().filter(|p| !p.1.is_nan()).collect();
    if w.is_empty() {
        return f64::NAN;
    }
    let vals = || w.iter().map(|p| p.1);
    match e.reduce.as_str() {
        "max" => vals().fold(f64::NEG_INFINITY, f64::max),
        "min" => vals().fold(f64::INFINITY, f64::min),
        "mean" => vals().sum::<f64>() / w.len() as f64,
        // The middle sample: a level read through splashes, where a few tall spikes are spray, not volume.
        "median" => {
            let mut s: Vec<f64> = vals().collect();
            s.sort_by(f64::total_cmp);
            let n = s.len();
            if n % 2 == 1 { s[n / 2] } else { 0.5 * (s[n / 2 - 1] + s[n / 2]) }
        }
        "last" => w[w.len() - 1].1,
        "first" => w[0].1,
        // The share of the first sample's amount gone by the last: matter leaving the world over the window.
        "loss" => 1.0 - w[w.len() - 1].1 / w[0].1,
        "span" => vals().fold(f64::NEG_INFINITY, f64::max) - vals().fold(f64::INFINITY, f64::min),
        "settle" => {
            let below = e.below.unwrap_or(0.0);
            // The first time from which every later sample in the window is at or below the threshold.
            let mut at = f64::INFINITY;
            for (t, v) in w.iter().rev() {
                if *v <= below { at = *t } else { break }
            }
            at - from
        }
        _ => f64::NAN,
    }
}

#[cfg(feature = "gpu")]
type Solver = Option<jp_gpu::GpuMatter>;
#[cfg(not(feature = "gpu"))]
type Solver = Option<()>;

/// A tick with the matter step on the GPU, read back every tick for the measures.
/// `warm`, the heat tool held this tick: its centre x, y and radius, m.
fn gpu_tick(
    sim: &mut Sim,
    cmds: &[jp_sim::Command],
    solver: &mut Solver,
    warm: Option<[f32; 3]>,
    light: Option<[f32; 3]>,
    pilot: Option<[f32; 3]>,
) -> Result<jp_sim::TickStats, String> {
    #[cfg(feature = "gpu")]
    {
        // The igniter (#154): its flame's gas in the air, and the tool at its high setting on the surface under it.
        if let (Some(g), Some([x, y, r])) = (solver.as_mut(), pilot) {
            g.pilot(x, y, r);
            g.warm(x, y, r, g.tool_levels()[2]);
        }
        if let (Some(g), Some([x, y, r])) = (solver.as_mut(), warm) {
            let level = g.tool_levels();
            g.warm(x, y, r, level[level[4] as usize]);
        }
        if let (Some(g), Some([x, y, r])) = (solver.as_mut(), light) {
            g.light(x, y, r);
        }
        sim.advance_with(cmds, |w, tb, st, dt| crate::run::gpu_step(solver, w, tb, st, dt, true))
    }
    #[cfg(not(feature = "gpu"))]
    {
        let _ = (sim, cmds, solver, warm, light, pilot);
        Err("built without the GPU solver".into())
    }
}

/// The air cell by cell where the GPU path has one, for the look measures and the picture.
fn air_field(solver: &Solver, pixel_m: f32) -> Result<Option<Field>, String> {
    #[cfg(feature = "gpu")]
    if let Some(g) = solver.as_ref().filter(|g| g.air_on()) {
        let f = g.air_field()?;
        let o = (g.origin_px.0 as f32 * pixel_m, g.origin_px.1 as f32 * pixel_m);
        return Ok(Some(Field {
            nx: f.nx,
            ny: f.ny,
            side_m: f.side_m,
            origin_m: o,
            pixel_m,
            t_c: f.t_c,
            soot: f.soot_kg_m3,
            steam: f.steam_kg_m3,
            o2_deficit: f.o2_deficit,
            depth: f.depth,
        }));
    }
    let _ = (solver, pixel_m);
    Ok(None)
}

pub fn run(case: &Case) -> Result<CaseRun, String> {
    run_seeing(case, &mut |_, _| {})
}

/// `run`, handing the sim to `see` at each sample, after the look is drawn: for examples that draw it other ways.
/// A flats case runs on the live GPU path instead (ADR 0059), unseen.
pub fn run_seeing(case: &Case, see: &mut dyn FnMut(&Sim, View)) -> Result<CaseRun, String> {
    if case.flats.is_some() {
        #[cfg(feature = "gpu")]
        return super::flats::run(case);
        #[cfg(not(feature = "gpu"))]
        return Err(format!("{}: flats cases need the GPU", case.id));
    }
    if case.coupled {
        #[cfg(feature = "gpu")]
        return super::coupled::run(case);
        #[cfg(not(feature = "gpu"))]
        return Err(format!("{}: coupled cases need the GPU", case.id));
    }
    let (table, settings) = case.data()?;
    let commands = case.commands(&table, settings.tick_hz)?;
    let warms = case.warms(settings.tick_hz);
    let lights = case.lights(settings.tick_hz);
    let pilots = case.pilots(settings.tick_hz);
    let hz = settings.tick_hz;
    let mut sim = Sim::new(table, settings, 0x5eed);
    sim.settings.settle.enabled &= !case.gpu;
    let mut solver = None;
    let [w, h] = case.world;
    let view = View { x0: 0, y0: 0, w: (w + 2 * WALL) as usize, h: (h + WALL + if case.lid { WALL } else { 0 }) as usize };
    let ticks = (case.seconds * f64::from(hz)).round() as u64;
    let every = ((f64::from(hz) / case.sample_hz).round() as u64).max(1);
    let window = (case.sample_hz.round() as usize).max(1);
    let filters: Vec<Filter> = case
        .series
        .iter()
        .map(|sp| {
            let material = match &sp.material {
                Some(n) => Some(sim.table.id(n).ok_or(format!("{}: no material {n}", case.id))?.0),
                None => None,
            };
            let region = sp.region.map(|r| [(r[0] + WALL) as f32, (r[1] + WALL) as f32, (r[2] + WALL) as f32, (r[3] + WALL) as f32]);
            Ok(Filter { material, region, body: sp.body })
        })
        .collect::<Result<_, String>>()?;
    let all = Filter { material: None, region: None, body: None };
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
    let mut tr = Tracker::default();
    tr.mass_each_tick = case.series.iter().any(|sp| sp.measure == "mass_worst");
    // Per interval: wall time, particle-substeps, and the worst of the solver's counts.
    let (mut ms, mut work, mut sub, mut pcg, mut cells, mut guard, mut n) = (0.0f64, 0.0f64, 0u32, 0u32, 0u32, 0u32, 0u32);
    let (mut ms_all, mut work_all) = (0.0f64, 0.0f64);
    for tick in 0..=ticks {
        if tick > 0 {
            let cmds: Vec<_> = commands.iter().filter(|c| c.tick == tick - 1).map(|c| c.command.clone()).collect();
            let t0 = std::time::Instant::now();
            let warm = warms.iter().find(|w| (w.0..w.1).contains(&(tick - 1))).map(|w| w.2);
            let light = lights.iter().find(|w| (w.0..w.1).contains(&(tick - 1))).map(|w| w.2);
            let pilot = pilots.iter().find(|w| (w.0..w.1).contains(&(tick - 1))).map(|w| w.2);
            let st = if case.gpu { gpu_tick(&mut sim, &cmds, &mut solver, warm, light, pilot)? } else { sim.advance(&cmds) };
            let dt = t0.elapsed().as_secs_f64() * 1e3;
            let wk = f64::from(st.particles) * f64::from(st.matter.substeps);
            (ms, work, n) = (ms + dt, work + wk, n + 1);
            (ms_all, work_all) = (ms_all + dt, work_all + wk);
            sub = sub.max(st.matter.substeps);
            pcg = pcg.max(st.matter.pcg_iterations_max);
            cells = cells.max(st.matter.grid_cells);
            guard += u32::from(st.matter.hit_substep_guard);
            tr.tick(&sim);
        }
        if tick % every != 0 {
            continue;
        }
        out.t.push(sim.seconds());
        let nn = f64::from(n.max(1));
        let pts = measure::Points::of(&sim);
        let field = air_field(&solver, sim.settings.pixel_size_m)?;
        tr.air_look = field.as_ref().map(Field::look);
        // Per pixel of loose matter, moving or settled: the cost of the world's matter, which settling is for.
        let count = pts.x.len().max(1) as f64;
        let defaults = [ms / nn, ms / nn * 1e3 / count, work / nn, f64::from(sub), f64::from(pcg), f64::from(cells), f64::from(guard)];
        for (i, v) in defaults.iter().enumerate() {
            out.series[i].2.push(*v);
        }
        for (j, name) in
            ["particles", "settled", "awake", "mass_kg", "speed_mean", "speed_max", "moving", "flicker", "drift_px_s", "bodies_awake"].iter().enumerate()
        {
            out.series[defaults.len() + j].2.push(measure::take(name, &sim, &pts, &all, &tr, window)?);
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
        tr.sampled(&sim, &pts, window);
        (ms, work, sub, pcg, cells, guard, n) = (0.0, 0.0, 0, 0, 0, 0, 0);
        let mut look = render(&sim.snapshot(), &sim.table, view);
        if let Some(f) = &field {
            f.paint(&mut look, view);
        }
        out.speed.push(speed_view(&look, &sim, view));
        out.look.push(look);
        out.heat.push(heat_sample(&sim, &pts));
        see(&sim, view);
    }
    out.hash = sim.hash();
    out.ms_tick = ms_all / ticks.max(1) as f64;
    out.work = work_all / ticks.max(1) as f64;
    judge(&mut out, &[])?;
    Ok(out)
}

/// An expectation every case of a kind carries, on a series it records by default.
pub(super) fn always(series: &str, reduce: &str, range: [f64; 2], kind: &str, basis: &str) -> Expect {
    Expect { series: series.into(), reduce: reduce.into(), from: None, to: None, below: None, range, kind: kind.into(), basis: basis.into(), when: None }
}

/// Judges the case's expectations, `extra`, and the substep guard every case carries, on the recorded series.
pub(super) fn judge(out: &mut CaseRun, extra: &[Expect]) -> Result<(), String> {
    let case = out.case.clone();
    let mut expects = case.expect.clone();
    expects.extend_from_slice(extra);
    // Every case: the substep guard is never hit (a blow-up, not a throttle).
    expects.push(always("guard", "max", [0.0, 0.0], "speed", "the substep guard is a blow-up detector; hitting it means the step was cut short"));
    let applies = |e: &Expect| match e.when.as_deref().and_then(|w| w.split_once('=')) {
        Some((k, v)) => case.set.get(k).is_some_and(|x| super::toml_text(x) == v),
        None => true,
    };
    for e in expects.into_iter().filter(|e| applies(e)) {
        let v = out.col(&e.series).ok_or(format!("{}: expect on unknown series {}", case.id, e.series))?;
        let value = reduce(&e, &out.t, v, case.seconds);
        let pass = value.is_finite() && value >= e.range[0] && value <= e.range[1];
        out.judged.push(Judged { expect: e, value, pass });
    }
    Ok(())
}
