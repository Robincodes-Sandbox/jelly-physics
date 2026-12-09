//! Fixed-ground pressure vessels, multi-directional radial cracking & rigid-body shard detachment (`vessels` branch).
//!
//! Vessels (Ring, Box, Cup — plus any sealed fixed-ground cavity drawn by hand with the Fixed pen) live
//! natively in the fixed terrain grid (`Command::Fill` + `live.set_ground`), giving 100% leak-proof,
//! zero-jitter fluid & grain containment at full frame rate while intact.
//!
//! When the unstoppable hose keeps pumping liquid or granular matter (e.g. sand) into a sealed cavity past
//! 100% fill, a bounded whole-cavity flood fill detects the closed enclosure at any size or quality level,
//! computes both bulk compression (`avg_occ`) and jammed-core pressure (`max_core_occ`), and applies radial
//! hoop stress around the entire 360° perimeter wall (Barlow's law, scaled by material strength & wall thickness):
//! - High-strain walls glow on the Pressure/Stress map (`P`), with stress concentrations at corners & thin spots.
//! - Multi-angle radial fault lines (3–4 directions for brittle concrete/glass/brick/rock/plaster/ice; 1–2
//!   tearing slits for ductile steel/wood) grow visible dark hairline cracks outward through the wall.
//! - At failure, the cracks snap cleanly through the wall thickness (`World::break_cell`), throwing debris chips
//!   and pressurized blowdown jets. Any disconnected wall arcs no longer anchored to the floor/terrain
//!   immediately detach into real colliding, tumbling `jp-bodies` rigid-body chunks blasted outward radially!

mod bodies;
mod ground;
mod pressure;
mod shards;

use std::collections::{HashMap, HashSet};

use jp_materials::{Family, MaterialId};
use jp_sim::{Command, PixelRect};

use crate::strike::{self, World};

/// FX event code for a vessel wall crack / burst (consumed by `public/viewer/guns.js`).
pub(crate) const FX_VESSEL_BURST: f32 = 7.0;

const MIN_PARTICLES: u32 = 32;
const MAX_VESSEL_RADIUS: i32 = 84;

/// Per-material overpressure burst resistance and fracture mode.
#[derive(Clone, Copy, Debug)]
struct WallStrength {
    /// Cavity pressure excess needed to rapidly fracture a 3 px wall.
    burst_excess: f32,
    /// Brittle solids nucleate 3–4 radial cracks in all directions and shatter into flying chunks;
    /// ductile materials tear 1–2 localized slits first.
    brittle: bool,
    /// Target number of well-spaced radial crack directions around a sealed perimeter.
    max_cracks: usize,
}

fn wall_strength(name: &str) -> WallStrength {
    match name {
        "plaster" => WallStrength { burst_excess: 0.11, brittle: true, max_cracks: 4 },
        "ice" => WallStrength { burst_excess: 0.13, brittle: true, max_cracks: 4 },
        "wood" => WallStrength { burst_excess: 0.17, brittle: false, max_cracks: 2 },
        "glass" => WallStrength { burst_excess: 0.16, brittle: true, max_cracks: 5 },
        "brick" => WallStrength { burst_excess: 0.21, brittle: true, max_cracks: 4 },
        "concrete" => WallStrength { burst_excess: 0.25, brittle: true, max_cracks: 4 },
        "rock" | "basalt" => WallStrength { burst_excess: 0.32, brittle: true, max_cracks: 4 },
        "steel" => WallStrength { burst_excess: 0.42, brittle: false, max_cracks: 2 },
        _ => WallStrength { burst_excess: 0.24, brittle: true, max_cracks: 4 },
    }
}

#[derive(Clone, Copy, Default)]
struct Fill {
    particles: u64,
    grains: u64,
    crowded: usize,
}

/// Live overpressure cracking, strain & shard-detachment tracker over the fixed terrain grid.
#[derive(Default)]
pub(crate) struct Vessels {
    w: i32,
    h: i32,
    /// Last `sensed.copy_tick` processed so we only scan when fresh GPU particle positions arrive.
    last_copy_tick: f64,
    last_ground_revision: Option<u64>,
    /// Scratch per-pixel total particle count (`w * h`).
    occ: Vec<u16>,
    ground: ground::Ground,
    bodies: bodies::BodyVessels,
    /// Only occupied pixels inside sealed cavities are cleared for the next readback.
    occupied: Vec<usize>,
    fill: Vec<Fill>,
    /// Crowded (`occ >= 2`) pixel indices grouped by cavity id (reused across readbacks, O(crowded) per cavity).
    crowded_by_cavity: Vec<Vec<usize>>,
    grain: Vec<bool>,
    strengths: Vec<WallStrength>,
    /// Scratch generation-stamped BFS visit buffer (`w * h`, zero allocations per tick).
    visit: Vec<u32>,
    visit_gen: u32,
    /// Cumulative fatigue damage per wall pixel (0..1+); >= 0.38 draws visible dark hairline cracks.
    damage: HashMap<(i32, i32), f32>,
    /// Wall pixels already visually darkened as hairline cracks.
    cracked_vis: HashSet<(i32, i32)>,
    /// Live stress/crack overlay points: `[x_px, y_px, stress_0_1, cracked_0_1]` * N.
    overlay: Vec<f32>,
    overlay_revision: u32,
    /// Peak normalized stress (0..1.5) seen on the latest tick (for diagnostics/telemetry).
    pub(crate) peak_stress: f32,
    /// Total wall cells ruptured since reset.
    pub(crate) ruptured_cells: u32,
    /// Total rigid-body shards detached since reset.
    pub(crate) detached_shards: u32,
    /// Outbound crack/burst FX tuples (6 floats each, matching `explosives.fx` format).
    fx: Vec<f32>,
    rng: u64,
}

impl Vessels {
    pub(crate) fn new(table: &jp_materials::Table) -> Vessels {
        let grain = (0..=table.len()).map(|id| table.family(MaterialId(id as u16)) == Some(Family::Granular)).collect();
        let strengths = (0..=table.len())
            .map(|id| wall_strength(table.get(MaterialId(id as u16)).map_or("", |m| m.name.as_str())))
            .collect();
        Vessels {
            ground: ground::Ground::new(table),
            grain,
            strengths,
            rng: 0x9e37_79b9_7f4a_7c15,
            ..Vessels::default()
        }
    }

    fn strength_of(&self, mat_id: u16) -> WallStrength {
        self.strengths.get(mat_id as usize).copied().unwrap_or_else(|| wall_strength(""))
    }

    pub(crate) fn resize(&mut self, w: i32, h: i32) {
        self.w = w.max(0);
        self.h = h.max(0);
        let n = self.w as usize * self.h as usize;
        self.ground.resize(self.w, self.h);
        self.clear_runtime();
        self.occ.resize(n, 0);
        self.visit.resize(n, 0);
    }

    pub(crate) fn clear_runtime(&mut self) {
        self.last_copy_tick = -1.0;
        self.last_ground_revision = None;
        self.damage.clear();
        self.cracked_vis.clear();
        self.bodies.clear_runtime();
        for p in self.occupied.drain(..) {
            self.occ[p] = 0;
        }
        self.clear_overlay();
        self.peak_stress = 0.0;
        self.ruptured_cells = 0;
        self.detached_shards = 0;
        self.fx.clear();
    }

    fn density(sim: &jp_sim::Sim) -> i32 {
        jp_scene::scenes::sandbox_density_at(sim.settings.pixel_size_m, sim.settings.play_pixel_m).max(1)
    }

    pub(crate) fn needs_particles(&mut self, sim: &jp_sim::Sim, count: u32) -> bool {
        if count < MIN_PARTICLES {
            return false;
        }
        let d = Self::density(sim);
        self.ground.refresh(sim, jp_scene::scenes::WALL * d, d);
        let has_body_cavities = self.bodies.refresh(sim, d);
        !self.ground.cavities.is_empty() || has_body_cavities
    }

    /// True when `(x, y)` sits inside any closed fixed-ground or rigid-body cavity.
    pub(crate) fn in_sealed_cavity(&mut self, sim: &jp_sim::Sim, x: i32, y: i32) -> bool {
        let d = Self::density(sim);
        self.ground.refresh(sim, jp_scene::scenes::WALL * d, d);
        if self.ground.in_sealed_cavity(x, y) {
            return true;
        }
        self.bodies.refresh(sim, d) && self.bodies.in_sealed_cavity(sim, x, y)
    }

    /// Carves and shatters non-vehicle rigid bodies caught within an explosive blast radius.
    pub(crate) fn shatter_bodies_in_blast(&mut self, world: &mut World<'_>, cx: f32, cy: f32, reach_px: f32, w_kg: f32) {
        bodies::BodyVessels::shatter_in_blast(self, world, cx, cy, reach_px, w_kg);
    }

    fn clear_overlay(&mut self) {
        if !self.overlay.is_empty() {
            self.overlay_revision = self.overlay_revision.wrapping_add(1);
            self.overlay.clear();
        }
    }

    pub(crate) fn overlay_revision(&self) -> u32 {
        self.overlay_revision
    }

    pub(crate) fn has_fx(&self) -> bool {
        !self.fx.is_empty()
    }

    /// Clears fatigue/crack records inside an edited or erased rectangle.
    pub(crate) fn clear_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.damage.retain(|&(x, y), _| x < x0 || x >= x1 || y < y0 || y >= y1);
        self.cracked_vis.retain(|&(x, y)| x < x0 || x >= x1 || y < y0 || y >= y1);
        filter_overlay(&mut self.overlay, |x, y| x < x0 || x >= x1 || y < y0 || y >= y1, &mut self.overlay_revision);
    }

    pub(crate) fn stress_overlay(&self) -> &[f32] {
        &self.overlay
    }

    pub(crate) fn take_fx(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.fx)
    }

    fn next_f32(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.rng >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn next_gen(&mut self) -> u32 {
        self.visit_gen = self.visit_gen.wrapping_add(1);
        if self.visit_gen == 0 {
            self.visit.fill(0);
            self.visit_gen = 1;
        }
        self.visit_gen
    }

    /// Stamps a hollow fixed-ground Ring (`shape=0`), Box (`shape=1`), or open-top Cup (`shape=2`)
    /// centred at world pixel `(cx, cy)` with outer radius `radius_px` and wall thickness `wall_px`.
    /// Returns the number of solid wall pixels painted.
    pub(crate) fn paint_vessel(
        &mut self,
        world: &mut World<'_>,
        shape: u32,
        material: u16,
        (cx, cy): (i32, i32),
        radius_px: i32,
        wall_px: i32,
    ) -> u32 {
        let m = MaterialId(material);
        if world.sim.table.family(m) != Some(Family::Solid) {
            return 0;
        }
        let d = Self::density(world.sim);
        let border = jp_scene::scenes::WALL * d;
        let max_r = (MAX_VESSEL_RADIUS * d).min(self.w.min(self.h) / 2 - border - 2).max(10);
        let r_out = radius_px.clamp(10, max_r);
        let thick = wall_px.clamp(2, 14 * d).min(r_out - 4).max(2);
        let r_in = r_out - thick;

        let x0 = cx.saturating_sub(r_out).max(border);
        let x1 = cx.saturating_add(r_out + 1).min(self.w - border);
        let y0 = cy.saturating_sub(r_out).max(border);
        let y1 = cy.saturating_add(r_out + 1).min(self.h - 2);
        if x0 >= x1 || y0 >= y1 {
            return 0;
        }

        let r_out_sq = (r_out as f32 + 0.35) * (r_out as f32 + 0.35);
        let r_in_sq = (r_in as f32 - 0.15).max(0.0) * (r_in as f32 - 0.15).max(0.0);
        let mut painted = 0u32;

        // Paint horizontal runs per row so Command::Fill stays fast and clean.
        for y in y0..y1 {
            let dy = (y - cy) as f32;
            let mut run_start: Option<i32> = None;
            for x in x0..=x1 {
                let inside = if x < x1 {
                    let dx = (x - cx) as f32;
                    match shape {
                        // Ring: hollow circle
                        0 => {
                            let d2 = dx * dx + dy * dy;
                            d2 <= r_out_sq && d2 >= r_in_sq
                        }
                        // Box: hollow square
                        1 => {
                            let ax = dx.abs();
                            let ay = dy.abs();
                            ax <= r_out as f32 && ay <= r_out as f32 && (ax >= r_in as f32 || ay >= r_in as f32)
                        }
                        // Cup: open-top U-shape (left, bottom, right walls)
                        _ => {
                            let ax = dx.abs();
                            let ay = dy.abs();
                            ax <= r_out as f32 && ay <= r_out as f32 && (ax >= r_in as f32 || dy <= -(r_in as f32))
                        }
                    }
                } else {
                    false
                };

                match (run_start, inside) {
                    (None, true) => run_start = Some(x),
                    (Some(sx), false) => {
                        world.sim.edit(&Command::Fill { material: m, rect: PixelRect { x0: sx, y0: y, x1: x, y1: y + 1 } });
                        // Clear any trapped loose particles inside the newly drawn solid wall.
                        world.live.erase(sx, y, x, y + 1);
                        painted += (x - sx) as u32;
                        run_start = None;
                    }
                    _ => {}
                }
            }
        }

        if painted > 0 {
            strike::ground(world.sim, world.live, x0, y0, x1, y1);
            self.clear_rect(x0, y0, x1, y1);
        }
        painted
    }
}

fn filter_overlay(overlay: &mut Vec<f32>, keep: impl Fn(i32, i32) -> bool, revision: &mut u32) {
    let mut to = 0;
    for from in (0..overlay.len()).step_by(4) {
        if keep(overlay[from] as i32, overlay[from + 1] as i32) {
            overlay.copy_within(from..from + 4, to);
            to += 4;
        }
    }
    if to != overlay.len() {
        overlay.truncate(to);
        *revision = revision.wrapping_add(1);
    }
}

/// Deterministic spatial hash in `[0, 1)` so symmetric circles initiate realistic cracks at subtle weak points.
fn hash01(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0x00ff_ffff) as f32 / (0x0100_0000u32 as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_burst_strengths_order_physically() {
        let plaster = wall_strength("plaster");
        let wood = wall_strength("wood");
        let glass = wall_strength("glass");
        let concrete = wall_strength("concrete");
        let steel = wall_strength("steel");
        assert!(plaster.burst_excess < wood.burst_excess);
        assert!(wood.burst_excess < concrete.burst_excess);
        assert!(concrete.burst_excess < steel.burst_excess);
        assert!(glass.brittle && concrete.brittle && !steel.brittle && !wood.brittle);
        assert!(concrete.max_cracks >= 4 && glass.max_cracks >= 4);
    }
}
