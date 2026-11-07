//! The laser cannon (pixel-game-4#111) on the live solver: jp-play's `Laser` marches the rays through [`World`], the
//! loose matter's heat goes to the engine's heat pass, the char's gas and flame to its air. Glue only.

use crate::GpuView;
use crate::strike::World;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl GpuView {
    /// The laser's row as JSON: power W and diameter mm, the defaults and the sliders' ends.
    pub fn laser_row(&self) -> String {
        let r = &self.play.laser.row;
        format!(
            r#"{{"power":{},"power_min":{},"power_max":{},"diameter":{},"diameter_min":{},"diameter_max":{}}}"#,
            r.power_w, r.power_min_w, r.power_max_w, r.diameter_mm, r.diameter_min_mm, r.diameter_max_mm
        )
    }

    /// One tick of the beam from world pixel (x, y) aimed `aim_rad` from +x, `power_w` over `diameter_mm`. Returns,
    /// as numbers: the rays' count and each ray's x0, y0, x1, y1; the hot cells' count and each one's x, y and share
    /// of its melting heat; then the sweep m/s, the energy a square metre J/m², the loose stops this tick, and the
    /// ledger since the start: emitted, slab's share, reflected, absorbed by ground, spent melting, conducted away,
    /// handed to the engine, left the world, J; melted, charred, kg; absorbed by bodies, J. What the engine took of its share it tallies on
    /// the GPU (`take_beam_j`), read where the heat pass is read.
    pub fn beam(&mut self, x: f32, y: f32, aim_rad: f32, power_w: f32, diameter_mm: f32) -> Vec<f32> {
        let dt = self.tick_s;
        let now = self.ticks as f64 * f64::from(dt);
        let melt = self.sim.table.id(&self.play.laser.row.melt).map(|m| m.0);
        let s = self.sim.settings.pixel_size_m;
        let shot = {
            let mut world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            self.play.laser.fire(&mut world, (x, y), aim_rad, power_w, diameter_mm * 1e-3, melt, now, dt)
        };
        for p in &shot.spots {
            self.live.beam(p[0] * s, p[1] * s, shot.u, p[2]);
        }
        for p in &shot.puffs {
            self.live.puff(p[0] * s, p[1] * s, p[2], p[3], p[4]);
        }
        for p in &shot.fires {
            self.live.matter.light(p[0] * s, p[1] * s, 2.0 * s);
        }
        let mut out = vec![shot.rays.len() as f32];
        out.extend(shot.rays.iter().flatten());
        out.push(shot.glow.len() as f32);
        out.extend(shot.glow.iter().flatten());
        let g = self.play.laser.ledger;
        out.extend_from_slice(&[shot.sweep_m_s, shot.e_area_j_m2, shot.spots.len() as f32]);
        let l = [g.emitted_j, g.slab_j, g.reflected_j, g.ground_j, g.spent_j, g.conducted_j, g.loose_j, g.out_j, g.melted_kg, g.charred_kg, g.body_j];
        out.extend(l.iter().map(|&v| v as f32));
        out.push(shot.blown as f32);
        out
    }

    /// The trigger let go: the next press's sweep starts afresh.
    pub fn beam_off(&mut self) {
        self.play.laser.release();
    }
}

#[wasm_bindgen]
impl GpuView {
    /// The charge slider's ends and the launcher's own, g TNT equivalent, as JSON.
    pub fn charge_row(&self) -> String {
        let r = &self.play.charge;
        let own = self.play.guns.iter().find(|g| g.charge_g > 0.0).map_or(0.0, |g| g.charge_g);
        format!(r#"{{"min":{},"max":{},"own":{own}}}"#, r.charge_min_g, r.charge_max_g)
    }

    /// The charge every fused gun that carries one goes off with, g TNT equivalent; zero or less, each gun's own.
    pub fn set_charge(&mut self, g: f32) {
        self.play.charge_g = (g > 0.0).then(|| g.clamp(self.play.charge.charge_min_g, self.play.charge.charge_max_g));
    }
}
