//! The matter solver: liquid and granular particles on a staggered (MAC) grid with spacing two pixels, APIC
//! transfers, a variable-density pressure projection, and frictional yield for grains (brief 5.2 to 5.4,
//! granular candidate A).
//!
//! Reads: particles, fixed world pixels (as solid boundaries). Writes: particles only.

mod granular;
mod grid;
mod multigrid;
mod project;
mod transfer;

use grid::Mac;
use jp_materials::{MatterSettings, Table};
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

/// Owns the grid and its scratch buffers between ticks; no physics state survives a tick outside the particles.
#[derive(Default)]
pub struct MatterSolver {
    mac: Mac,
}

impl MatterSolver {
    pub fn step(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt_s: f32) -> StepStats {
        let mut stats = StepStats::default();
        if world.particles.is_empty() {
            return stats;
        }
        let h = 2.0 * params.pixel_size_m;
        let s = &params.settings;
        let mut elapsed = 0.0f32;
        let mut n = 0u32;
        while elapsed < dt_s {
            let vmax = max_speed(world);
            stats.max_speed_m_s = stats.max_speed_m_s.max(vmax);
            let remaining = dt_s - elapsed;
            let left = s.max_substeps.saturating_sub(n).max(1) as f32;
            let mut sub = (s.cfl * h / vmax.max(1e-6)).min(remaining);
            if sub < remaining / left {
                sub = remaining / left;
                stats.hit_substep_guard = n + 1 >= s.max_substeps;
            }
            if remaining - sub < 1e-7 * dt_s {
                sub = remaining;
            }
            let r = self.substep(world, table, params, sub);
            stats.pcg_iterations_max = stats.pcg_iterations_max.max(r.0);
            stats.pcg_residual_max = stats.pcg_residual_max.max(r.1);
            elapsed += sub;
            n += 1;
        }
        stats.substeps = n;
        stats.grid_cells = (self.mac.nx * self.mac.ny) as u32;
        stats
    }

    fn substep(&mut self, world: &mut World, table: &Table, params: &MatterParams, dt: f32) -> (u32, f32) {
        let mac = &mut self.mac;
        mac.fit(&world.particles, params.pixel_size_m);
        mac.particle_to_grid(&world.particles);
        mac.classify(world, table, params);
        mac.apply_gravity(dt, params.gravity_m_s2);
        mac.enforce_solids();
        let solve = project::project(mac, dt, &params.settings);
        granular::friction(mac, dt);
        mac.enforce_solids();
        mac.extrapolate(3);
        mac.grid_to_particle(&mut world.particles);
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
        mac.advect(&mut world.particles, &mu, dt);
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
