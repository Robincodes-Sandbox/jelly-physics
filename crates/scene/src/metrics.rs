//! One row of profiling metrics per tick, the same columns in the browser (`?metrics=1`) and under `jp state`: what
//! moved between particles and pixels this tick, what the solver did, where the matter is, and the mass it holds.

use jp_materials::MaterialId;
use jp_sim::{Sim, TICK_PHASES};
use jp_world::{CHUNK_SIZE, FLAG_ANCHORED, FLAG_SETTLED};

/// The columns `row` fills, in order.
pub const COLUMNS: [&str; 22] = [
    "tick",
    "particles",
    "added",
    "woken",
    "settled",
    "left",
    "settled_px",
    "ground_px",
    "loose_px",
    "bodies",
    "substeps",
    "guard",
    "pcg_iter",
    "pcg_residual",
    "max_speed_m_s",
    "grid_cells",
    "y_min_px",
    "y_max_px",
    "particle_kg",
    "pixel_kg",
    "outflow_kg",
    "chunks",
];

/// The phase columns, ms each, after `COLUMNS` when the sim has a clock.
pub fn phase_columns() -> Vec<String> {
    TICK_PHASES.iter().chain(jp_matter::PHASES.iter()).map(|p| format!("{p}_ms")).collect()
}

/// The metrics of the tick just run.
pub fn row(sim: &Sim) -> [f64; COLUMNS.len()] {
    let t = &sim.last;
    let s = sim.settings.pixel_size_m;
    let p = &sim.world.particles;
    let (mut settled, mut ground, mut loose, mut pixel_kg) = (0u32, 0u32, 0u32, 0.0f64);
    let mass: Vec<f64> = (0..=sim.table.len()).map(|id| sim.table.get(MaterialId(id as u16)).map_or(0.0, |m| f64::from(m.pixel_mass_kg(s)))).collect();
    for (_, c) in sim.world.chunks() {
        if c.count == 0 {
            continue;
        }
        for i in 0..(CHUNK_SIZE * CHUNK_SIZE) as usize {
            let m = c.material[i];
            if m == 0 {
                continue;
            }
            pixel_kg += mass.get(m as usize).copied().unwrap_or(0.0);
            match c.flags[i] {
                f if f & FLAG_ANCHORED != 0 => ground += 1,
                f if f & FLAG_SETTLED != 0 => settled += 1,
                _ => loose += 1,
            }
        }
    }
    let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
    for &y in &p.y_m {
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    let px = |y: f32| if y.is_finite() { f64::from(y / s) } else { 0.0 };
    [
        sim.tick as f64,
        f64::from(t.particles),
        f64::from(t.added),
        f64::from(t.woken),
        f64::from(t.settled),
        f64::from(t.left),
        f64::from(settled),
        f64::from(ground),
        f64::from(loose),
        f64::from(t.bodies),
        f64::from(t.matter.substeps),
        f64::from(u8::from(t.matter.hit_substep_guard)),
        f64::from(t.matter.pcg_iterations_max),
        f64::from(t.matter.pcg_residual_max),
        f64::from(t.matter.max_speed_m_s),
        f64::from(t.matter.grid_cells),
        px(y0),
        px(y1),
        p.total_mass_kg(),
        pixel_kg,
        sim.outflow_kg,
        sim.world.chunk_count() as f64,
    ]
}
