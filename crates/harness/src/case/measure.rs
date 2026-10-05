//! What a case can record. Each measure is one number from the simulation now, over the particles a filter keeps
//! (a material, a region inside the walls). Coordinates out are inside the walls, as the case file writes them.
//!
//! Two measures follow particles by id across time, which is what the eye judges as jitter:
//! - `flicker`: the fraction of particles whose pixel changes from one tick to the next, averaged over the samples'
//!   interval. A pile at rest scores 0; a crawling one does not, even when its mean speed looks small.
//! - `drift_px_s`: mean distance moved over the last second, in pixels a second: net creep, not vibration.

use crate::measures as m;
use crate::scenes::WALL;
use jp_sim::Sim;
use std::collections::{HashMap, VecDeque};

/// A particle slower than this counts as resting for a surface: the heap as seen, not its creep.
const SURFACE_REST_M_S: f32 = 0.05;

pub struct Filter {
    pub material: Option<u16>,
    /// World pixels x0, y0, x1, y1.
    pub region: Option<[f32; 4]>,
    pub body: Option<usize>,
}

impl Filter {
    fn keeps(&self, sim: &Sim, k: usize) -> bool {
        let p = &sim.world.particles;
        let s = sim.settings.pixel_size_m;
        if self.material.is_some_and(|id| p.material[k] != id) {
            return false;
        }
        let Some([x0, y0, x1, y1]) = self.region else { return true };
        let (x, y) = (p.x_m[k] / s, p.y_m[k] / s);
        x >= x0 && x < x1 && y >= y0 && y < y1
    }
}

/// Per-particle memory between samples: the pixel each was in last tick, how many times it changed pixel since the
/// last sample, and positions at past samples.
#[derive(Default)]
pub struct Tracker {
    pixel: HashMap<u32, (i32, i32)>,
    changes: HashMap<u32, u32>,
    ticks: u32,
    past: VecDeque<HashMap<u32, (f32, f32)>>,
}

impl Tracker {
    /// After every tick.
    pub fn tick(&mut self, sim: &Sim) {
        let p = &sim.world.particles;
        let s = sim.settings.pixel_size_m;
        for k in 0..p.x_m.len() {
            let px = ((p.x_m[k] / s).floor() as i32, (p.y_m[k] / s).floor() as i32);
            if let Some(old) = self.pixel.insert(p.id[k], px)
                && old != px
            {
                *self.changes.entry(p.id[k]).or_insert(0) += 1;
            }
        }
        self.ticks += 1;
    }

    /// After every sample is taken: positions remembered for `window` samples back, change counts cleared.
    pub fn sampled(&mut self, sim: &Sim, window: usize) {
        let p = &sim.world.particles;
        let s = sim.settings.pixel_size_m;
        self.past.push_back((0..p.x_m.len()).map(|k| (p.id[k], (p.x_m[k] / s, p.y_m[k] / s))).collect());
        while self.past.len() > window + 1 {
            self.past.pop_front();
        }
        self.changes.clear();
        self.ticks = 0;
        let alive: std::collections::HashSet<u32> = p.id.iter().copied().collect();
        self.pixel.retain(|id, _| alive.contains(id));
    }
}

pub fn unit(measure: &str) -> &'static str {
    match measure {
        "count" | "bodies_awake" | "body_count" => "",
        "mass_kg" | "outflow_kg" => "kg",
        "ke_j" => "J",
        "speed_mean" | "speed_max" | "body_speed_m_s" => "m/s",
        "moving" | "flicker" | "packing" | "heap_aspect" | "body_tilt" => "",
        "drift_px_s" => "px/s",
        "repose_deg" => "deg",
        _ => "px",
    }
}

pub const NAMES: &[&str] = &[
    "count", "mass_kg", "ke_j", "speed_mean", "speed_max", "moving", "flicker", "drift_px_s", "com_x_px", "com_y_px",
    "top_px", "front_px", "back_px", "repose_deg", "heap_peak_px", "heap_aspect", "packing", "level_px",
    "level_spread_px", "body_x_px", "body_y_px", "body_tilt", "body_speed_m_s", "body_count", "bodies_awake", "outflow_kg",
];

/// One measure now. `window` is the number of samples in a second, for drift.
pub fn take(name: &str, sim: &Sim, f: &Filter, tr: &Tracker, window: usize) -> Result<f64, String> {
    let p = &sim.world.particles;
    let s = sim.settings.pixel_size_m;
    let w = WALL as f32;
    let keep: Vec<usize> = (0..p.x_m.len()).filter(|&k| f.keeps(sim, k)).collect();
    let n = keep.len() as f64;
    let speed = |k: usize| f64::from(p.vx_m_s[k].hypot(p.vy_m_s[k]));
    let mean = |v: &dyn Fn(usize) -> f64| if keep.is_empty() { 0.0 } else { keep.iter().map(|&k| v(k)).sum::<f64>() / n };
    let fold = |v: &dyn Fn(usize) -> f64, max: bool| {
        keep.iter().map(|&k| v(k)).fold(if max { f64::NEG_INFINITY } else { f64::INFINITY }, |a, b| if max { a.max(b) } else { a.min(b) })
    };
    let x = |k: usize| f64::from(p.x_m[k] / s - w);
    let y = |k: usize| f64::from(p.y_m[k] / s - w);
    let body = || sim.bodies.iter().nth(f.body.unwrap_or(0)).ok_or(format!("{name}: no body {}", f.body.unwrap_or(0)));
    // Surfaces: the top particle per column over the region's columns (or the whole floor).
    let surface = |rest: f32| {
        let (x0, x1) = f.region.map_or((WALL, WALL + 10_000), |r| (r[0] as i32, r[2] as i32));
        let x1 = x1.min(keep.iter().map(|&k| (p.x_m[k] / s) as i32 + 1).max().unwrap_or(x0));
        let floor = f.region.map_or(w, |r| r[1]);
        let px: Vec<f32> = keep.iter().map(|&k| p.x_m[k] / s).collect();
        let py: Vec<f32> = keep.iter().map(|&k| p.y_m[k] / s).collect();
        let sp: Vec<f32> = keep.iter().map(|&k| p.vx_m_s[k].hypot(p.vy_m_s[k])).collect();
        let x0 = x0.max(px.iter().fold(f32::INFINITY, |a, &b| a.min(b)) as i32);
        (m::surface_profile(&px, &py, &sp, x0, x1, floor, rest), m::heap_profile(&px, &sp, x0, x1, rest))
    };
    Ok(match name {
        "count" => n,
        "mass_kg" => keep.iter().map(|&k| f64::from(p.mass_kg[k])).sum(),
        "ke_j" => keep.iter().map(|&k| 0.5 * f64::from(p.mass_kg[k]) * speed(k) * speed(k)).sum(),
        "speed_mean" => mean(&speed),
        "speed_max" => if keep.is_empty() { 0.0 } else { fold(&speed, true) },
        "moving" => mean(&|k| f64::from(u8::from(speed(k) > f64::from(s)))),
        "flicker" => {
            if keep.is_empty() || tr.ticks == 0 {
                0.0
            } else {
                let c: u32 = keep.iter().map(|&k| tr.changes.get(&p.id[k]).copied().unwrap_or(0)).sum();
                f64::from(c) / (n * f64::from(tr.ticks))
            }
        }
        "drift_px_s" => {
            let Some(old) = tr.past.front().filter(|_| tr.past.len() > window) else { return Ok(f64::NAN) };
            let d: Vec<f64> = keep
                .iter()
                .filter_map(|&k| old.get(&p.id[k]).map(|o| f64::from((p.x_m[k] / s - o.0).hypot(p.y_m[k] / s - o.1))))
                .collect();
            if d.is_empty() { 0.0 } else { d.iter().sum::<f64>() / d.len() as f64 }
        }
        "com_x_px" => mean(&x),
        "com_y_px" => mean(&y),
        "top_px" => fold(&y, true),
        "front_px" => fold(&x, true),
        "back_px" => fold(&x, false),
        "repose_deg" => {
            let (prof, _) = surface(SURFACE_REST_M_S);
            m::flank_angles(&prof).map_or(f64::NAN, |(a, b)| f64::from(0.5 * (a + b)))
        }
        "heap_peak_px" => f64::from(surface(SURFACE_REST_M_S).0.iter().fold(0.0f32, |a, &b| a.max(b))),
        "heap_aspect" => f64::from(m::aspect(&surface(SURFACE_REST_M_S).0)),
        "packing" => {
            let (prof, counts) = surface(SURFACE_REST_M_S);
            f64::from(m::packing(&counts, &prof))
        }
        "level_px" | "level_spread_px" => {
            let (prof, _) = surface(f32::INFINITY);
            let cols: Vec<f64> = prof.iter().filter(|&&h| h > 0.0).map(|&h| f64::from(h)).collect();
            if cols.is_empty() {
                f64::NAN
            } else if name == "level_px" {
                cols.iter().sum::<f64>() / cols.len() as f64
            } else {
                cols.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b)) - cols.iter().fold(f64::INFINITY, |a, &b| a.min(b))
            }
        }
        "body_x_px" | "body_y_px" | "body_tilt" | "body_speed_m_s" => {
            // NaN until the body exists: commands at tick 0 land in the first step.
            let Ok((b, q)) = body() else { return Ok(f64::NAN) };
            let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            match name {
                "body_x_px" => f64::from((q.x_m + cx * q.cos - cy * q.sin) / s - w),
                "body_y_px" => f64::from((q.y_m + cx * q.sin + cy * q.cos) / s - w),
                "body_tilt" => f64::from(q.sin),
                _ => f64::from(q.vx_m_s.hypot(q.vy_m_s)),
            }
        }
        "body_count" => sim.bodies.iter().count() as f64,
        "bodies_awake" => sim.bodies.iter().filter(|(_, q)| !q.sleeping).count() as f64,
        "outflow_kg" => sim.outflow_kg,
        _ => return Err(format!("no measure {name}; known: {}", NAMES.join(", "))),
    })
}
