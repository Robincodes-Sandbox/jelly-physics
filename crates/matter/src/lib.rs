//! The matter solver: liquid and granular particles on a staggered (MAC) grid with spacing two pixels, APIC
//! transfers, a variable-density pressure projection, and frictional yield for grains (brief 5.2 to 5.4,
//! granular candidate A).
//!
//! Reads: particles, fixed world pixels (as solid boundaries). Writes: particles only.

mod band;
pub mod compact;
mod elastoplastic;
mod granular;
mod grid;
mod multigrid;
pub mod probe;
mod project;
mod slip;
mod transfer;
mod viscosity;

use grid::Mac;
use jp_materials::{GranularModel, MatterSettings, Table};
use jp_world::World;
pub use probe::{Probe, STAGES};

#[derive(Clone, Debug)]
pub struct MatterParams {
    pub pixel_size_m: f32,
    pub gravity_m_s2: f32,
    pub settings: MatterSettings,
    /// The overhead band (ADR 0078): matter above its top edge flies apart from the grid. None for a world with no
    /// terrain, whose grid has no top.
    pub band: Option<jp_world::Band>,
    /// The still air's density the band's drag sees, kg/m3.
    pub air_kg_m3: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepStats {
    pub substeps: u32,
    pub hit_substep_guard: bool,
    pub pcg_iterations_max: u32,
    pub pcg_residual_max: f32,
    pub max_speed_m_s: f32,
    pub grid_cells: u32,
    /// Heat the matter gave up this tick, J, to the air, the surroundings and as latent heat; the GPU path's (ADR 0045),
    /// zero on the CPU's.
    pub heat_to_air_j: f64,
    /// Heat the GPU path's temperature guard took this tick, J: the hot end (positive) and the cold (negative).
    pub heat_clamp_j: [f64; 2],
    /// Energy the GPU path's change-of-form mass bookkeeping moved this tick, J: before less after (pixel-game-4#149).
    pub heat_mass_j: f64,
    /// The air over the matter (ADR 0052); the GPU path's, read only when the particles are, zero otherwise.
    pub air: AirStats,
    pub salt: SaltStats,
}

/// The salt after a tick (ADR 0053): in grains and dissolved, kg, and its exact count of units; the most a liquid
/// particle holds, kg a kg of water; the densest solution, kg/m3; the dissolved salt's mean height, m; dissolved in the
/// tick, kg. `units` is zero where nothing dissolves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SaltStats {
    pub grains_kg: f64,
    pub dissolved_kg: f64,
    pub units: u64,
    pub max_kg_kg: f64,
    pub densest_kg_m3: f64,
    pub salt_y_m: f64,
    pub tick_kg: f64,
}

/// The air after a tick, and what crossed in or out of it during the tick (ADR 0052).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AirStats {
    /// Its heat above the ambient, J; its hottest cell, C; its fastest speed, m/s; velocities not finite.
    pub heat_j: f64,
    pub hottest_c: f32,
    pub fastest_m_s: f32,
    pub non_finite: u32,
    /// Fuel vapour, oxygen used, soot and steam in it, kg.
    pub kg: [f64; 4],
    /// In the tick: heat J and the four masses kg out through the open sides and top; fuel burned; vapour boiled off
    /// the matter, fuel then steam; heat the 2000 C guard took; heat the tool put in; heat the soot radiated away.
    pub out_j: f64,
    pub out_kg: [f64; 4],
    pub burned_kg: f64,
    pub boiled_kg: [f64; 2],
    /// Off-slice pool fuel kg, extra thermal J, and total thermal input J to air (#154).
    pub column_sources: [f64; 3],
    pub clamped_j: f64,
    pub tool_j: f64,
    pub radiated_j: f64,
    /// Fire and smoke pixels alive (ADR 0074).
    pub gas_px: [u32; 2],
}

/// The matter step's phases, timed when a clock is set (`MatterSolver::clock`).
pub const PHASES: [&str; 7] = ["p2g", "classify", "forces", "project", "friction", "g2p", "advect"];

/// Owns the grid and its scratch buffers between ticks. Outside the particles, the one physics state that survives a
/// tick is the friction's warm start (ADR 0025).
#[derive(Default)]
pub struct MatterSolver {
    mac: Mac,
    warm: granular::Warm,
    shift: Vec<[f32; 4]>,
    /// Compaction (ADR 0102): each material's line, and each particle's volume over a loose pixel's this substep.
    lines: Vec<Option<jp_materials::Line>>,
    ratio: Vec<f32>,
    slip: Vec<f32>,
    u_old: Vec<f32>,
    v_old: Vec<f32>,
    /// A wall clock in ms, set only by a profiler: it times the phases and never touches the results, so the CPU
    /// reference stays clock-free.
    pub clock: Option<fn() -> f64>,
    /// Ms per phase over the last step, in `PHASES` order; zero without a clock.
    pub phase_ms: [f64; PHASES.len()],
    /// The momentum budget of the next step, when set (ADR 0033); cleared by nobody but the caller.
    pub probe: Option<Probe>,
}

impl MatterSolver {
    /// The last step's pressure, Pa, at world pixel (x, y) where moving matter is (`Mac::pressure_at_px`).
    pub fn pressure_at_px(&self, x: i32, y: i32) -> Option<f32> {
        self.mac.pressure_at_px(x, y)
    }

    /// The state a save keeps: the friction's warm start. Everything else is rebuilt each substep.
    pub fn write_warm(&self, w: &mut jp_base::bytes::Writer) {
        self.warm.write(w);
    }

    pub fn read_warm(&mut self, r: &mut jp_base::bytes::Reader) -> Result<(), String> {
        self.warm = granular::Warm::read(r)?;
        Ok(())
    }

    pub fn step(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt_s: f32) -> StepStats {
        jp_base::par::install(|| self.step_on_pool(world, table, params, dt_s))
    }

    fn step_on_pool(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt_s: f32) -> StepStats {
        let mut stats = StepStats::default();
        self.phase_ms = [0.0; PHASES.len()];
        if world.particles.is_empty() {
            return stats;
        }
        let h = 2.0 * params.pixel_size_m;
        let s = &params.settings;
        let lame = if s.granular_model == GranularModel::Elastoplastic { elastoplastic::lame(table) } else { Vec::new() };
        let wave = elastoplastic::wave_speed(&world.particles, &lame);
        let mut elapsed = 0.0f32;
        let mut n = 0u32;
        if let Some(pr) = self.probe.as_mut() {
            pr.begin_tick(&world.particles, dt_s);
        }
        while elapsed < dt_s {
            let vmax = max_speed(world);
            stats.max_speed_m_s = stats.max_speed_m_s.max(vmax);
            let remaining = dt_s - elapsed;
            let left = s.max_substeps.saturating_sub(n).max(1) as f32;
            let mut sub = (s.cfl * h / vmax.max(1e-6)).min(s.max_substep_s).min(remaining);
            if let Some(c) = wave {
                sub = sub.min(s.elastic_cfl * h / c);
            }
            if sub < remaining / left {
                sub = remaining / left;
                stats.hit_substep_guard = n + 1 >= s.max_substeps;
            }
            if remaining - sub < 1e-7 * dt_s {
                sub = remaining;
            }
            let elastic = if wave.is_some() { Some(lame.as_slice()) } else { None };
            // The band's particles leave the grid for the substep and fly, then go back where they were in the order.
            let above = params.band.and_then(|b| band::mask(&world.particles, &b).map(|m| (b, m)));
            let r = match above {
                None => self.substep(world, table, params, sub, elastic),
                Some((b, mask)) => {
                    let mut up = world.particles.split(&mask);
                    let r = if world.particles.is_empty() { (0, 0.0) } else { self.substep(world, table, params, sub, elastic) };
                    let air = (params.air_kg_m3, params.settings.slip_drag_coefficient);
                    band::fly(&mut up, world, table, &b, (params.pixel_size_m, params.gravity_m_s2, sub), air);
                    world.particles.merge(up, &mask);
                    r
                }
            };
            stats.pcg_iterations_max = stats.pcg_iterations_max.max(r.0);
            stats.pcg_residual_max = stats.pcg_residual_max.max(r.1);
            elapsed += sub;
            n += 1;
        }
        if let Some(pr) = self.probe.as_mut() {
            pr.end_tick(&world.particles, params.pixel_size_m);
            pr.kinds(&self.mac);
        }
        stats.substeps = n;
        stats.grid_cells = (self.mac.nx * self.mac.ny) as u32;
        stats
    }

    /// `elastic` holds the Lame constants when elastoplastic grains are present (candidate B, ADR 0009).
    fn substep(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt: f32, elastic: Option<&[Option<elastoplastic::Lame>]>) -> (u32, f32) {
        let clock = self.clock;
        let mut t = clock.map_or(0.0, |c| c());
        let mut lap = |ms: &mut [f64; PHASES.len()], i: usize| {
            if let Some(c) = clock {
                let now = c();
                ms[i] += now - t;
                t = now;
            }
        };
        let ms = &mut self.phase_ms;
        let mac = &mut self.mac;
        let probe = &mut self.probe;
        mac.fit(&world.particles, params.pixel_size_m);
        self.shift.clear();
        if let Some(l) = elastic {
            elastoplastic::stress_shift(&world.particles, l, dt, 2.0 * params.pixel_size_m, &mut self.shift);
        }
        self.lines = compact::lines(table);
        let compacts = compact::ratios(&world.particles, &self.lines, &mut self.ratio);
        mac.particle_to_grid(&world.particles, &self.shift, &self.ratio);
        lap(ms, 0);
        // The FLIP fraction a substep keeps: a particle's own motion relaxes to the grid's over flip_relax_s, so the
        // damping is the same however many substeps a tick takes. Implicit Euler, no platform exp.
        let tau = params.settings.flip_relax_s;
        let flip = if tau > 0.0 { tau / (tau + dt) } else { 0.0 };
        if flip > 0.0 {
            mac.extrapolated_copy(3, &mut self.u_old, &mut self.v_old);
        }
        mac.classify(world, table, params, &self.ratio);
        if let Some(pr) = probe.as_mut() {
            pr.snapshot(mac);
        }
        let mut mark = |mac: &Mac, stage: usize| {
            if let Some(pr) = probe.as_mut() {
                pr.mark(mac, stage, dt);
            }
        };
        lap(ms, 1);
        // Before gravity: diffusing the gravity step against no-slip walls leaves a shear the projection cannot
        // remove, and a liquid at rest starts to turn.
        viscosity::diffuse(mac, dt, &params.settings);
        mark(mac, probe::VISCOSITY);
        mac.apply_gravity(dt, params.gravity_m_s2);
        mark(mac, probe::GRAVITY);
        if elastic.is_some() {
            elastoplastic::boundary_friction(mac);
        }
        mac.enforce_solids();
        mark(mac, probe::WALLS);
        lap(ms, 2);
        let solve = project::project(mac, dt, &params.settings);
        mark(mac, probe::PRESSURE);
        lap(ms, 3);
        let frictional = params.settings.granular_model == GranularModel::Frictional;
        if frictional {
            granular::friction(mac, &mut self.warm, dt, params.gravity_m_s2.abs(), params.settings.friction_iterations, params.settings.friction_tolerance_m_s);
        }
        if compacts {
            let load = granular::overburden(mac, params.gravity_m_s2.abs());
            compact::update(mac, &mut world.particles, &self.lines, &load);
        }
        mac.enforce_solids();
        // ADR 0020: part of the frictional model. The elastoplastic model's bands were measured with these faces
        // carrying gravity; it keeps them until it retires.
        if frictional {
            mac.invalidate_free_faces();
        }
        mac.extrapolate(3);
        mark(mac, probe::WALLS);
        lap(ms, 4);
        // FLIP for liquids only: grains take the grid's velocity, so the friction the grid applied stays applied.
        let blend: Vec<f32> = (0..=table.len())
            .map(|id| match table.get(jp_materials::MaterialId(id as u16)) {
                Some(m) if m.family == jp_materials::Family::Liquid => flip,
                _ => 0.0,
            })
            .collect();
        mac.grid_to_particle(&mut world.particles, (&self.u_old, &self.v_old), &blend);
        if let Some(l) = elastic {
            elastoplastic::deform(&mut world.particles, l, mac, dt);
        }
        lap(ms, 5);
        // Coulomb coefficient per material id against terrain: tan(phi) for grains, none for liquids.
        let mu: Vec<f32> = (0..=table.len())
            .map(|id| match table.get(jp_materials::MaterialId(id as u16)) {
                Some(m) if m.family == jp_materials::Family::Granular => {
                    let sp = jp_base::dmath::sin(m.friction_angle_deg * jp_base::dmath::DEG);
                    sp / jp_base::dmath::sqrt(1.0 - sp * sp)
                }
                _ => 0.0,
            })
            .collect();
        slip::vertical(mac, &world.particles, params.gravity_m_s2, params.settings.slip_drag_coefficient, &mut self.slip);
        mac.advect(&mut world.particles, &mu, &self.slip, dt);
        lap(ms, 6);
        solve
    }
}

fn max_speed(world: &World) -> f32 {
    let p = &world.particles;
    let mut m = 0.0f32;
    for i in 0..p.len() {
        let v2 = p.vx_m_s[i] * p.vx_m_s[i] + p.vy_m_s[i] * p.vy_m_s[i];
        m = m.max(v2);
    }
    jp_base::dmath::sqrt(m)
}
