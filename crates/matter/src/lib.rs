//! The matter solver: liquid and granular particles on a staggered (MAC) grid with spacing two pixels, APIC
//! transfers, a variable-density pressure projection, and frictional yield for grains (brief 5.2 to 5.4,
//! granular candidate A).
//!
//! Reads: particles, fixed world pixels (as solid boundaries). Writes: particles only.

mod elastoplastic;
mod slip;
mod viscosity;
mod granular;
mod grid;
mod multigrid;
mod project;
mod transfer;

use grid::Mac;
use jp_materials::{GranularModel, MatterSettings, Table};
use jp_world::World;

#[derive(Clone, Debug)]
pub struct MatterParams {
    pub pixel_size_m: f32,
    pub gravity_m_s2: f32,
    pub settings: MatterSettings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepStats {
    pub substeps: u32,
    pub hit_substep_guard: bool,
    pub pcg_iterations_max: u32,
    pub pcg_residual_max: f32,
    pub max_speed_m_s: f32,
    pub grid_cells: u32,
}

/// Owns the grid and its scratch buffers between ticks. Outside the particles, the one physics state that survives a
/// tick is the friction's warm start (ADR 0025).
#[derive(Default)]
pub struct MatterSolver {
    mac: Mac,
    warm: granular::Warm,
    shift: Vec<[f32; 4]>,
    slip: Vec<f32>,
    u_old: Vec<f32>,
    v_old: Vec<f32>,
}

impl MatterSolver {
    pub fn step(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt_s: f32) -> StepStats {
        jp_base::par::install(|| self.step_on_pool(world, table, params, dt_s))
    }

    fn step_on_pool(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt_s: f32) -> StepStats {
        let mut stats = StepStats::default();
        if world.particles.is_empty() {
            return stats;
        }
        let h = 2.0 * params.pixel_size_m;
        let s = &params.settings;
        let lame = if s.granular_model == GranularModel::Elastoplastic { elastoplastic::lame(table) } else { Vec::new() };
        let wave = elastoplastic::wave_speed(&world.particles, &lame);
        let mut elapsed = 0.0f32;
        let mut n = 0u32;
        while elapsed < dt_s {
            let vmax = max_speed(world);
            stats.max_speed_m_s = stats.max_speed_m_s.max(vmax);
            let remaining = dt_s - elapsed;
            let left = s.max_substeps.saturating_sub(n).max(1) as f32;
            let mut sub = (s.cfl * h / vmax.max(1e-6)).min(remaining);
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
            let r = self.substep(world, table, params, sub, elastic);
            stats.pcg_iterations_max = stats.pcg_iterations_max.max(r.0);
            stats.pcg_residual_max = stats.pcg_residual_max.max(r.1);
            elapsed += sub;
            n += 1;
        }
        stats.substeps = n;
        stats.grid_cells = (self.mac.nx * self.mac.ny) as u32;
        stats
    }

    /// `elastic` holds the Lame constants when elastoplastic grains are present (candidate B, ADR 0009).
    fn substep(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt: f32, elastic: Option<&[Option<elastoplastic::Lame>]>) -> (u32, f32) {
        let mac = &mut self.mac;
        mac.fit(&world.particles, params.pixel_size_m);
        self.shift.clear();
        if let Some(l) = elastic {
            elastoplastic::stress_shift(&world.particles, l, dt, 2.0 * params.pixel_size_m, &mut self.shift);
        }
        mac.particle_to_grid(&world.particles, &self.shift);
        // The FLIP fraction a substep keeps: a particle's own motion relaxes to the grid's over flip_relax_s, so the
        // damping is the same however many substeps a tick takes. Implicit Euler, no platform exp.
        let tau = params.settings.flip_relax_s;
        let flip = if tau > 0.0 { tau / (tau + dt) } else { 0.0 };
        if flip > 0.0 {
            mac.extrapolated_copy(3, &mut self.u_old, &mut self.v_old);
        }
        mac.classify(world, table, params);
        // Before gravity: diffusing the gravity step against no-slip walls leaves a shear the projection cannot
        // remove, and a liquid at rest starts to turn.
        viscosity::diffuse(mac, dt, &params.settings);
        mac.apply_gravity(dt, params.gravity_m_s2);
        if elastic.is_some() {
            elastoplastic::boundary_friction(mac);
        }
        mac.enforce_solids();
        let solve = project::project(mac, dt, &params.settings);
        let frictional = params.settings.granular_model == GranularModel::Frictional;
        if frictional {
            granular::friction(mac, &mut self.warm, dt, params.gravity_m_s2.abs(), params.settings.friction_iterations, params.settings.friction_tolerance_m_s);
        }
        mac.enforce_solids();
        // ADR 0020: part of the frictional model. The elastoplastic model's bands were measured with these faces
        // carrying gravity; it keeps them until it retires.
        if frictional {
            mac.invalidate_free_faces();
        }
        mac.extrapolate(3);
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
