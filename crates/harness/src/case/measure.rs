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
use jp_world::{CHUNK_SIZE, FLAG_SETTLED};
use std::collections::{HashMap, VecDeque};

/// A particle slower than this counts as resting for a surface: the heap as seen, not its creep.
const SURFACE_REST_M_S: f32 = 0.05;
/// Matter faster than this is moving for `churn`, m/s: the same 5 cm/s as a resting surface, at any pixel size.
const CHURN_M_S: f64 = 0.05;

pub struct Filter {
    pub material: Option<u16>,
    /// World pixels x0, y0, x1, y1.
    pub region: Option<[f32; 4]>,
    pub body: Option<usize>,
}

/// Loose matter as points in world pixels: the particles, then settled pixels at their centres, at rest and without
/// an id (ADR 0019). Every matter measure reads these, so a heap is the same heap asleep or awake.
pub struct Points {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    pub material: Vec<u16>,
    pub mass_kg: Vec<f32>,
    /// J/kg from 20 C (ADR 0045).
    pub enthalpy: Vec<f32>,
    /// ln(V / V_loose) (ADR 0102); 0 for a settled pixel.
    pub dilation: Vec<f32>,
    pub id: Vec<Option<u32>>,
    pub particles: usize,
}

impl Points {
    pub fn of(sim: &Sim) -> Points {
        let p = &sim.world.particles;
        let s = sim.settings.pixel_size_m;
        let mut out = Points {
            x: p.x_m.iter().map(|x| x / s).collect(),
            y: p.y_m.iter().map(|y| y / s).collect(),
            vx: p.vx_m_s.clone(),
            vy: p.vy_m_s.clone(),
            material: p.material.clone(),
            mass_kg: p.mass_kg.clone(),
            enthalpy: p.enthalpy_j_kg.clone(),
            dilation: p.dilation.clone(),
            id: p.id.iter().map(|&i| Some(i)).collect(),
            particles: p.len(),
        };
        for (k, c) in sim.world.chunks() {
            for i in 0..c.material.len() {
                if c.flags[i] & FLAG_SETTLED == 0 {
                    continue;
                }
                let Some(m) = sim.table.get(jp_materials::MaterialId(c.material[i])) else { continue };
                out.x.push((k.x * CHUNK_SIZE + i as i32 % CHUNK_SIZE) as f32 + 0.5);
                out.y.push((k.y * CHUNK_SIZE + i as i32 / CHUNK_SIZE) as f32 + 0.5);
                out.vx.push(0.0);
                out.vy.push(0.0);
                out.material.push(c.material[i]);
                out.mass_kg.push(m.pixel_mass_kg(s));
                out.enthalpy.push(c.enthalpy_j_kg[i]);
                out.dilation.push(0.0);
                out.id.push(None);
            }
        }
        out
    }
}

impl Filter {
    fn keeps(&self, p: &Points, k: usize) -> bool {
        if self.material.is_some_and(|id| p.material[k] != id) {
            return false;
        }
        let Some([x0, y0, x1, y1]) = self.region else { return true };
        let (x, y) = (p.x[k], p.y[k]);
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
    /// Heat lost to the air since the start, J (ADR 0045).
    pub heat_out_j: f64,
    /// The heat in the box plus what had left it, at the first sample with any, J.
    heat_start_j: Option<f64>,
    /// The same at the first sample, zero or not, J.
    heat_first_j: Option<f64>,
    /// All the loose matter's mass at the first sample, kg (`mass_kept`).
    mass_first_kg: Option<f64>,
    /// `mass_worst` (ADR 0102): the matter's mass summed after every tick, and the largest share it has moved by.
    pub mass_each_tick: bool,
    mass_worst: f64,
    /// The air's tallies summed since the start (ADR 0052): out through its open sides and top, heat J then fuel,
    /// oxygen used, soot and steam kg; fuel burned; vapour boiled, fuel then steam; heat the guard took; tool heat;
    /// heat the soot radiated away.
    pub air_out_j: f64,
    pub air_out_kg: [f64; 4],
    pub burned_kg: f64,
    pub boiled_kg: [f64; 2],
    pub column_sources: [f64; 3],
    pub clamped_j: f64,
    /// The matter's temperature guard since the start, J: hot end removed (positive), cold end added (negative).
    pub heat_clamp_j: [f64; 2],
    /// Energy the change of form's mass bookkeeping moved since the start, J (pixel-game-4#149): before less after.
    pub heat_mass_j: f64,
    pub tool_j: f64,
    pub radiated_j: f64,
    /// The air as drawn at the last sample, on the GPU path with air (`air_look`).
    pub air_look: Option<super::air_look::Look>,
    /// Salt (ADR 0053): dissolved since the start by the tally, kg; its units at the first tick.
    pub given_kg: f64,
    salt_first: Option<u64>,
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
        if let Some(m0) = self.mass_first_kg.filter(|&m| self.mass_each_tick && m > 0.0) {
            let m: f64 = Points::of(sim).mass_kg.iter().map(|&m| f64::from(m)).sum();
            self.mass_worst = self.mass_worst.max((m / m0 - 1.0).abs());
        }
        self.heat_out_j += sim.last.matter.heat_to_air_j;
        let a = &sim.last.matter.air;
        self.air_out_j += a.out_j;
        for s in 0..4 {
            self.air_out_kg[s] += a.out_kg[s];
        }
        self.burned_kg += a.burned_kg;
        self.boiled_kg[0] += a.boiled_kg[0];
        self.boiled_kg[1] += a.boiled_kg[1];
        for (sum, got) in self.column_sources.iter_mut().zip(a.column_sources) {
            *sum += got;
        }
        self.clamped_j += a.clamped_j;
        self.heat_clamp_j[0] += sim.last.matter.heat_clamp_j[0];
        self.heat_clamp_j[1] += sim.last.matter.heat_clamp_j[1];
        self.heat_mass_j += sim.last.matter.heat_mass_j;
        self.tool_j += a.tool_j;
        self.radiated_j += a.radiated_j;
        let salt = &sim.last.matter.salt;
        self.given_kg += salt.tick_kg;
        if salt.units > 0 {
            self.salt_first.get_or_insert(salt.units);
        }
    }

    /// After every sample is taken: positions remembered for `window` samples back, change counts cleared.
    pub fn sampled(&mut self, sim: &Sim, pts: &Points, window: usize) {
        if self.heat_start_j.is_none() {
            let h = heat(pts, &(0..pts.x.len()).collect::<Vec<_>>());
            self.heat_start_j = (h != 0.0).then_some(h + self.heat_out_j + self.heat_mass_j);
            self.heat_first_j.get_or_insert(h + self.heat_out_j);
        }
        if self.mass_first_kg.is_none_or(|m| m <= 0.0) {
            self.mass_first_kg = Some(pts.mass_kg.iter().map(|&m| f64::from(m)).sum());
        }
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
        "count" | "particles" | "settled" | "awake" | "bodies_awake" | "body_count" | "held_px" => "",
        "mass_kg" | "outflow_kg" => "kg",
        "ke_j" => "J",
        "speed_mean" | "speed_max" | "body_speed_m_s" => "m/s",
        "moving" | "churn" | "flicker" | "detached" | "coincident" | "packing" | "voids" | "heap_aspect" | "body_tilt" => "",
        "drift_px_s" => "px/s",
        "repose_deg" => "deg",
        "heat_j" | "heat_out_j" | "heat_balance_j" | "heat_mass_j" => "J",
        "heat_kept" | "mass_kept" | "mass_worst" | "air_energy_error" => "",
        "density_kg_m3" | "line_kg_m3" => "kg/m3",
        "temp_max_c" | "temp_min_c" | "temp_mean_c" | "air_hottest_c" => "C",
        "warm_centre_m" => "m",
        "air_heat_j" | "air_radiated_j" | "air_clamped_j" | "air_energy_balance_j" | "air_column_heat_j" => "J",
        "flame_m2" | "warm_air_m2" => "m2",
        "flame_height_m" | "flame_width_m" | "flame_top_m" | "warm_air_top_m" => "m",
        "o2_core" | "o2_edge" => "",
        "flame_core_c" => "C",
        "air_burn_kw" => "kW",
        "smoke_share" | "fog_share" => "",
        "air_speed_max" => "m/s",
        "air_non_finite" | "air_fire_px" | "air_smoke_px" | "o2_per_fuel" | "soot_per_fuel" | "water_per_fuel" | "salt_max_kg_kg" | "salt_units_change" => "",
        "brine_densest_kg_m3" => "kg/m3",
        "salt_height_px" => "px",
        m if m.starts_with("air_") || m.starts_with("boiled_") || m.ends_with("_kg") => "kg",
        _ => "px",
    }
}

pub const NAMES: &[&str] = &[
    "count",
    "held_px",
    "particles",
    "settled",
    "awake",
    "mass_kg",
    "ke_j",
    "speed_mean",
    "speed_max",
    "moving",
    "churn",
    "flicker",
    "detached",
    "drift_px_s",
    "com_x_px",
    "com_y_px",
    "top_px",
    "bottom_px",
    "front_px",
    "back_px",
    "repose_deg",
    "heap_peak_px",
    "heap_aspect",
    "packing",
    "voids",
    "level_px",
    "level_spread_px",
    "body_x_px",
    "body_y_px",
    "body_tilt",
    "body_speed_m_s",
    "body_count",
    "bodies_awake",
    "outflow_kg",
    "heat_j",
    "heat_out_j",
    "heat_kept",
    "mass_kept",
    "mass_worst",
    "density_kg_m3",
    "line_kg_m3",
    "heat_balance_j",
    "heat_clamp_hot_j",
    "heat_mass_j",
    "heat_clamp_cold_j",
    "vapour_held_j",
    "temp_max_c",
    "temp_min_c",
    "temp_mean_c",
    "warm_centre_m",
    "air_heat_j",
    "air_hottest_c",
    "air_speed_max",
    "air_non_finite",
    "air_fuel_kg",
    "air_o2_used_kg",
    "air_soot_kg",
    "air_steam_kg",
    "air_fire_px",
    "air_smoke_px",
    "boiled_fuel_kg",
    "boiled_steam_kg",
    "burned_kg",
    "steam_balance_kg",
    "fuel_balance_kg",
    "air_column_fuel_kg",
    "air_column_heat_j",
    "air_energy_balance_j",
    "air_energy_error",
    "o2_per_fuel",
    "soot_per_fuel",
    "water_per_fuel",
    "radiant_fraction",
    "air_radiated_j",
    "air_clamped_j",
    "flame_m2",
    "flame_height_m",
    "flame_width_m",
    "flame_top_m",
    "smoke_share",
    "fog_share",
    "warm_air_m2",
    "warm_air_top_m",
    "o2_core",
    "flame_core_c",
    "o2_edge",
    "air_burn_kw",
    "salt_grains_kg",
    "salt_dissolved_kg",
    "salt_given_kg",
    "salt_units_change",
    "salt_max_kg_kg",
    "brine_densest_kg_m3",
    "salt_height_px",
];

/// One measure now. `window` is the number of samples in a second, for drift.
pub fn take(name: &str, sim: &Sim, pts: &Points, f: &Filter, tr: &Tracker, window: usize) -> Result<f64, String> {
    let p = pts;
    let s = sim.settings.pixel_size_m;
    let w = WALL as f32;
    let keep: Vec<usize> = (0..p.x.len()).filter(|&k| f.keeps(p, k)).collect();
    let n = keep.len() as f64;
    let speed = |k: usize| f64::from(p.vx[k].hypot(p.vy[k]));
    let mean = |v: &dyn Fn(usize) -> f64| if keep.is_empty() { 0.0 } else { keep.iter().map(|&k| v(k)).sum::<f64>() / n };
    let fold = |v: &dyn Fn(usize) -> f64, max: bool| {
        keep.iter().map(|&k| v(k)).fold(if max { f64::NEG_INFINITY } else { f64::INFINITY }, |a, b| if max { a.max(b) } else { a.min(b) })
    };
    let x = |k: usize| f64::from(p.x[k] - w);
    let y = |k: usize| f64::from(p.y[k] - w);
    let body = || sim.bodies.iter().nth(f.body.unwrap_or(0)).ok_or(format!("{name}: no body {}", f.body.unwrap_or(0)));
    // Surfaces: the top particle per column over the region's columns (or the whole floor).
    let surface = |rest: f32| {
        let (x0, x1) = f.region.map_or((WALL, WALL + 10_000), |r| (r[0] as i32, r[2] as i32));
        let x1 = x1.min(keep.iter().map(|&k| p.x[k] as i32 + 1).max().unwrap_or(x0));
        let floor = f.region.map_or(w, |r| r[1]);
        let px: Vec<f32> = keep.iter().map(|&k| p.x[k]).collect();
        let py: Vec<f32> = keep.iter().map(|&k| p.y[k]).collect();
        let sp: Vec<f32> = keep.iter().map(|&k| p.vx[k].hypot(p.vy[k])).collect();
        let x0 = x0.max(px.iter().fold(f32::INFINITY, |a, &b| a.min(b)) as i32);
        (m::surface_profile(&px, &py, &sp, x0, x1, floor, rest), m::heap_profile(&px, &sp, x0, x1, rest))
    };
    Ok(match name {
        "count" => n,
        "particles" => keep.iter().filter(|&&k| k < p.particles).count() as f64,
        "settled" => keep.iter().filter(|&&k| k >= p.particles).count() as f64,
        // Anchored world pixels of a loose row (ADR 0106): a hung shape's pixels still held.
        "held_px" => sim
            .world
            .chunks()
            .map(|(_, c)| {
                c.material
                    .iter()
                    .zip(&c.flags)
                    .filter(|&(&m, &fl)| {
                        fl & jp_world::FLAG_ANCHORED != 0
                            && f.material.is_none_or(|id| m == id)
                            && sim.table.family(jp_materials::MaterialId(m)) != Some(jp_materials::Family::Solid)
                    })
                    .count()
            })
            .sum::<usize>() as f64,
        "awake" => {
            if keep.is_empty() {
                0.0
            } else {
                keep.iter().filter(|&&k| k < p.particles).count() as f64 / n
            }
        }
        "mass_kg" => keep.iter().map(|&k| f64::from(p.mass_kg[k])).sum(),
        "ke_j" => keep.iter().map(|&k| 0.5 * f64::from(p.mass_kg[k]) * speed(k) * speed(k)).sum(),
        "speed_mean" => mean(&speed),
        "speed_max" => {
            if keep.is_empty() {
                0.0
            } else {
                fold(&speed, true)
            }
        }
        "moving" => mean(&|k| f64::from(u8::from(speed(k) > f64::from(s)))),
        // The share over CHURN_M_S whatever the pixel, tools/pockets-map.py's churn (pixel-game-4#161).
        "churn" => mean(&|k| f64::from(u8::from(speed(k) > CHURN_M_S))),
        // Spray: the share of the kept particles with no other particle, of any material, in the 3 by 3 pixels
        // around their own. A thick liquid stretches into threads and sheets and should keep this near zero.
        "detached" => {
            let mut bins: std::collections::HashMap<(i32, i32), u32> = std::collections::HashMap::new();
            for k in 0..p.x.len() {
                *bins.entry((p.x[k].floor() as i32, p.y[k].floor() as i32)).or_default() += 1;
            }
            let alone = |k: usize| {
                let (i, j) = (p.x[k].floor() as i32, p.y[k].floor() as i32);
                let near: u32 = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b))).map(|c| bins.get(&c).copied().unwrap_or(0)).sum();
                near <= 1
            };
            if keep.is_empty() { 0.0 } else { keep.iter().filter(|&&k| alone(k)).count() as f64 / n }
        }
        // The share of the kept particles at exactly the position of another, to the bit (pixel-game-4#247). Two
        // particles at one point see the grid alike and never part again; a liquid should keep this at zero.
        "coincident" => {
            let mut at: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
            for &k in &keep {
                *at.entry((p.x[k].to_bits(), p.y[k].to_bits())).or_default() += 1;
            }
            let shared: u32 = at.values().filter(|&&c| c > 1).sum();
            if keep.is_empty() { 0.0 } else { f64::from(shared) / n }
        }
        "flicker" => {
            if keep.is_empty() || tr.ticks == 0 {
                0.0
            } else {
                let c: u32 = keep.iter().filter_map(|&k| p.id[k]).map(|id| tr.changes.get(&id).copied().unwrap_or(0)).sum();
                f64::from(c) / (n * f64::from(tr.ticks))
            }
        }
        "drift_px_s" => {
            let Some(old) = tr.past.front().filter(|_| tr.past.len() > window) else { return Ok(f64::NAN) };
            let d: Vec<f64> = keep
                .iter()
                // A settled pixel has not moved since it settled; its last second before that is not tracked.
                .filter_map(|&k| match p.id[k] {
                    Some(id) => old.get(&id).map(|o| f64::from((p.x[k] - o.0).hypot(p.y[k] - o.1))),
                    None => Some(0.0),
                })
                .collect();
            if d.is_empty() { 0.0 } else { d.iter().sum::<f64>() / d.len() as f64 }
        }
        "com_x_px" => mean(&x),
        "com_y_px" => mean(&y),
        "top_px" => fold(&y, true),
        "bottom_px" => fold(&y, false),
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
        "voids" => {
            // Empty pixels under each column's top occupied pixel, over all pixels there that are not terrain: the
            // dark holes a viewer sees in a bed of matter, asleep or awake.
            let occupied: std::collections::HashSet<(i32, i32)> = keep.iter().map(|&k| (p.x[k].floor() as i32, p.y[k].floor() as i32)).collect();
            let mut top: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
            for &(cx, cy) in &occupied {
                let t = top.entry(cx).or_insert(cy);
                *t = (*t).max(cy);
            }
            let (mut holes, mut all) = (0u32, 0u32);
            for (&cx, &t) in &top {
                for cy in WALL..=t {
                    let filled = occupied.contains(&(cx, cy));
                    if filled || sim.world.material_at(cx, cy) == jp_materials::MaterialId::EMPTY {
                        all += 1;
                        holes += u32::from(!filled);
                    }
                }
            }
            if all == 0 { f64::NAN } else { f64::from(holes) / f64::from(all) }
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
        // Heat from 20 C, J; what has left to the air since the start; temperatures, the mean weighted by capacity.
        "heat_j" => heat(p, &keep),
        "heat_out_j" => tr.heat_out_j,
        // The heat in the box plus what left it less the same at the first sample, J: zero when energy is kept, and
        // meaningful where the box starts at the ambient, its heat zero.
        "heat_balance_j" => heat(p, &keep) + tr.heat_out_j + tr.heat_mass_j - tr.heat_first_j.unwrap_or(0.0),
        "heat_mass_j" => tr.heat_mass_j,
        // All the matter's mass over its mass at the first sample (pixel-game-4#149): 1 when mass is kept through a change of form.
        "mass_worst" => tr.mass_worst,
        // Mass over the region's pixels as a 1.5 cm cube each, kg/m3 (ADR 0102): a band of a column's density.
        "density_kg_m3" => {
            let [x0, y0, x1, y1] = f.region.ok_or(format!("{name}: needs a region"))?;
            let col: Vec<usize> = (0..p.x.len()).filter(|&k| p.x[k] >= x0 && p.x[k] < x1 && f.material.is_none_or(|id| p.material[k] == id)).collect();
            let (py, mass): (Vec<f32>, Vec<f32>) = col.iter().map(|&k| (p.y[k], p.mass_kg[k])).unzip();
            f64::from(m::density(&py, &mass, y0, y1, x1 - x0, s))
        }
        // The density the compression line gives the kept particles, row density over exp(dilation), averaged.
        "line_kg_m3" => mean(&|k| {
            let row = sim.table.get(jp_materials::MaterialId(p.material[k])).map_or(0.0, |m| m.density_kg_m3);
            f64::from(row) / f64::from(p.dilation[k]).exp()
        }),
        "mass_kept" => match tr.mass_first_kg {
            Some(m0) if m0 > 0.0 => p.mass_kg.iter().map(|&m| f64::from(m)).sum::<f64>() / m0,
            _ => 1.0,
        },
        // What the matter's temperature guard took at the hot end and gave at the cold since the start, J (ADR 0087):
        // the balance above plus both is zero when the rest is kept.
        "heat_clamp_hot_j" => tr.heat_clamp_j[0],
        "heat_clamp_cold_j" => tr.heat_clamp_j[1],
        // The heat the liquids hold as vapour, J (ADR 0057): mass times the enthalpy past the boiling point.
        "vapour_held_j" => keep
            .iter()
            .map(|&k| {
                let Some(m) = sim.table.get(jp_materials::MaterialId(p.material[k])) else { return 0.0 };
                let Some(b) = m.boil_c.filter(|_| m.vapour_latent_j_kg > 0.0) else { return 0.0 };
                let ph = &m.phase;
                let h = p.enthalpy[k];
                let t = ph.melt_c + (h - h.clamp(ph.h_lo, ph.h_hi)) / m.specific_heat_j_kg_k;
                f64::from(p.mass_kg[k]) * f64::from(((t - b) * m.specific_heat_j_kg_k).max(0.0))
            })
            .sum(),
        // The heat in the box plus what left it, over the start: 1 when energy is kept.
        "heat_kept" => match tr.heat_start_j {
            Some(h0) if h0 != 0.0 => (heat(p, &keep) + tr.heat_out_j + tr.heat_mass_j) / h0,
            _ => 1.0,
        },
        // The height of the heat above the ambient, m: its centroid, each particle weighted by the heat it holds over
        // 20 C (ADR 0074). Warm liquid rising lifts it; conduction alone spreads it about where it went in.
        "warm_centre_m" => {
            let (mut wy, mut w) = (0.0f64, 0.0f64);
            for &k in &keep {
                let q = f64::from(p.enthalpy[k].max(0.0)) * f64::from(p.mass_kg[k]);
                (wy, w) = (wy + q * y(k) * f64::from(s), w + q);
            }
            if w > 0.0 { wy / w } else { f64::NAN }
        }
        "temp_max_c" | "temp_min_c" | "temp_mean_c" => {
            let c = |k: usize| f64::from(sim.table.get(jp_materials::MaterialId(p.material[k])).map_or(1.0, |m| m.specific_heat_j_kg_k));
            let row = |k: usize| sim.table.get(jp_materials::MaterialId(p.material[k]));
            let t = |k: usize| f64::from(row(k).map_or(jp_materials::AMBIENT_C, |m| m.temperature_at(p.enthalpy[k])));
            match name {
                "temp_max_c" => {
                    if keep.is_empty() {
                        f64::NAN
                    } else {
                        fold(&t, true)
                    }
                }
                "temp_min_c" => {
                    if keep.is_empty() {
                        f64::NAN
                    } else {
                        fold(&t, false)
                    }
                }
                _ => {
                    let w: f64 = keep.iter().map(|&k| f64::from(p.mass_kg[k]) * c(k)).sum();
                    keep.iter().map(|&k| f64::from(p.mass_kg[k]) * c(k) * t(k)).sum::<f64>() / w
                }
            }
        }
        "flame_m2" | "flame_height_m" | "flame_width_m" | "flame_top_m" | "smoke_share" | "fog_share" | "warm_air_m2" | "warm_air_top_m" | "o2_core"
        | "o2_edge" | "flame_core_c" => look(name, tr),
        name if name.starts_with("air_")
            || name.ends_with("_per_fuel")
            || name == "radiant_fraction"
            || name.ends_with("_balance_kg")
            || name.starts_with("boiled_")
            || name == "burned_kg" =>
        {
            air(name, sim, tr)
        }
        name if name.starts_with("salt_") || name.starts_with("brine_") => salt(name, sim, tr),
        _ => return Err(format!("no measure {name}; known: {}", NAMES.join(", "))),
    })
}

/// The air as the viewer draws it (`air_look`): NaN where there is none (the CPU path, or no air).
fn look(name: &str, tr: &Tracker) -> f64 {
    let Some(l) = tr.air_look else { return f64::NAN };
    match name {
        "flame_m2" => l.flame_m2,
        "flame_height_m" => l.flame_height_m,
        "flame_width_m" => l.flame_width_m,
        "flame_top_m" => l.flame_top_m,
        "smoke_share" => l.smoke_share,
        "fog_share" => l.fog_share,
        "warm_air_m2" => l.warm_m2,
        "o2_core" => l.o2_core,
        "o2_edge" => l.o2_edge,
        "flame_core_c" => l.core_c,
        _ => l.warm_top_m,
    }
}

/// The air's measures (ADR 0052): what it holds now, and since the start what boiled into it, burned in it and left it.
/// A balance is what the air holds and has lost less what it was given, kg: zero when it keeps its matter. Per fuel
/// burned: the oxygen used, soot and the water made (the steam less what boiled), NaN before any burns.
fn air(name: &str, sim: &Sim, tr: &Tracker) -> f64 {
    let a = &sim.last.matter.air;
    let has = |s: usize| a.kg[s] + tr.air_out_kg[s];
    let per = |v: f64| if tr.burned_kg > 0.0 { v / tr.burned_kg } else { f64::NAN };
    let balance =
        a.heat_j + tr.air_out_j + tr.radiated_j + tr.clamped_j - tr.tool_j - tr.column_sources[2] - tr.burned_kg * f64::from(sim.settings.air.combustion_j_kg);
    match name {
        "air_heat_j" => a.heat_j,
        "air_column_fuel_kg" => tr.column_sources[0],
        "air_column_heat_j" => tr.column_sources[1],
        "air_energy_balance_j" => balance,
        "air_energy_error" => balance / (tr.tool_j.abs() + tr.column_sources[2].abs() + tr.burned_kg * f64::from(sim.settings.air.combustion_j_kg)).max(1.0),
        "air_hottest_c" => f64::from(a.hottest_c),
        "air_speed_max" => f64::from(a.fastest_m_s),
        "air_non_finite" => f64::from(a.non_finite),
        "air_fuel_kg" => a.kg[0],
        "air_o2_used_kg" => a.kg[1],
        "air_soot_kg" => a.kg[2],
        "air_steam_kg" => a.kg[3],
        "air_burn_kw" => a.burned_kg * f64::from(sim.settings.tick_hz) * f64::from(sim.settings.air.combustion_j_kg) / 1e3,
        "air_fire_px" => f64::from(a.gas_px[0]),
        "air_smoke_px" => f64::from(a.gas_px[1]),
        "boiled_fuel_kg" => tr.boiled_kg[0],
        "boiled_steam_kg" => tr.boiled_kg[1],
        "burned_kg" => tr.burned_kg,
        "fuel_balance_kg" => has(0) + tr.burned_kg - tr.boiled_kg[0] - tr.column_sources[0],
        "steam_balance_kg" => has(3) - tr.boiled_kg[1] - f64::from(sim.settings.air.water_kg_kg) * tr.burned_kg,
        "o2_per_fuel" => per(has(1)),
        "soot_per_fuel" => per(has(2)),
        "water_per_fuel" => per(has(3) - tr.boiled_kg[1]),
        "air_radiated_j" => tr.radiated_j,
        "air_clamped_j" => tr.clamped_j,
        "radiant_fraction" => per(tr.radiated_j) / f64::from(sim.settings.air.combustion_j_kg),
        _ => f64::NAN,
    }
}

/// Dissolving's measures (ADR 0053): the salt in grains and dissolved now, kg; dissolved since the start by the tally;
/// the change in its exact count of units since the first tick, zero when it is kept; the most a liquid particle holds,
/// kg a kg of water; the densest solution; the dissolved salt's mean height. NaN before any salt.
fn salt(name: &str, sim: &Sim, tr: &Tracker) -> f64 {
    let s = &sim.last.matter.salt;
    if s.units == 0 {
        return f64::NAN;
    }
    match name {
        "salt_grains_kg" => s.grains_kg,
        "salt_dissolved_kg" => s.dissolved_kg,
        "salt_given_kg" => tr.given_kg,
        "salt_units_change" => s.units as f64 - tr.salt_first.map_or(s.units as f64, |u| u as f64),
        "salt_max_kg_kg" => s.max_kg_kg,
        "brine_densest_kg_m3" => s.densest_kg_m3,
        "salt_height_px" => s.salt_y_m / f64::from(sim.settings.pixel_size_m) - f64::from(WALL),
        _ => f64::NAN,
    }
}

/// The heat of particles `keep`, J from 20 C.
fn heat(p: &Points, keep: &[usize]) -> f64 {
    keep.iter().map(|&k| f64::from(p.mass_kg[k]) * f64::from(p.enthalpy[k])).sum()
}
