//! Layouts and held ground on the live solver (pixel-game-4#224, BRIEF 5.8): a layout's ground laid into the sim and
//! the GPU's terrain, and once a tick, after the cuts since the last (the game's breaks, the eraser), what lost its hold
//! falls (`Sim::detach`): bodies through the coupling, grains placed at rest. Glue only.

use crate::GpuView;
use wasm_bindgen::prelude::*;

/// The hold since the layout was laid, for probes. Mass in kg as ground, rho s^3 a pixel.
#[derive(Default)]
pub(crate) struct Ledger {
    /// Whether anything is held: worlds without a layout never detach, and pay nothing.
    pub(crate) on: bool,
    detaches: u32,
    bodies: Vec<u32>,
    pixels: u64,
    body_px: u64,
    ground_kg: f64,
    body_kg: f64,
    loose: u64,
    loose_ground_kg: f64,
    refused: u64,
    searched: u64,
    undecided: u64,
}

impl GpuView {
    /// Before a tick: what the cuts since the last cut off falls.
    pub(crate) fn detach_cut(&mut self) {
        if !self.hold.on {
            self.sensed.cut.clear();
            return;
        }
        if self.sensed.cut.is_empty() {
            return;
        }
        let mut cut = std::mem::take(&mut self.sensed.cut);
        let d = self.sim.detach(&cut);
        let e = jp_scene::look::EDGE_REACH_PX;
        for r in cut.iter().chain(&d.rects) {
            crate::strike::ground(&self.sim, &mut self.live, r.x0 - e, r.y0 - e, r.x1 + e, r.y1 + e);
        }
        cut.clear();
        self.sensed.cut = cut;
        let h = &mut self.hold;
        h.detaches += 1;
        h.searched += u64::from(d.searched);
        h.undecided += u64::from(d.undecided);
        if d.pixels == 0 {
            return;
        }
        let s = self.sim.settings.pixel_size_m;
        let s3 = f64::from(s).powi(3);
        for l in &d.loose {
            let kg = self.sim.table.get(l.from).map_or(0.0, |m| f64::from(m.density_kg_m3) * s3);
            // A hung shape's grain keeps its packing and temperature (ADR 0106).
            let placed = if l.dilation != 0.0 || l.temp_c.is_some() {
                self.live.place_shape(&[[l.x_m, l.y_m, l.dilation, l.temp_c.unwrap_or(f32::NAN)]], l.material.0) == 1
            } else {
                self.live.place_moving(l.x_m / s, l.y_m / s, 0.0, 0.0, l.material.0)
            };
            if placed {
                h.loose += 1;
                h.loose_ground_kg += kg;
            } else {
                h.refused += 1;
            }
        }
        h.bodies.extend(&d.bodies);
        h.pixels += u64::from(d.pixels);
        h.body_px += u64::from(d.body_px);
        h.ground_kg += d.ground_kg;
        h.body_kg += d.body_kg;
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Lays layout `name` (`data/layouts/`) into the world, fitted to the sandbox: its ground fixed and held, its
    /// loose matter at rest. False for no such layout.
    pub fn layout(&mut self, name: &str) -> bool {
        let Ok(laid) = jp_scene::layout::lay(name, &self.sim.table, self.sim.settings.pixel_size_m) else { return false };
        for r in jp_scene::layout::apply(&mut self.sim, &laid) {
            crate::strike::ground(&self.sim, &mut self.live, r.x0, r.y0, r.x1, r.y1);
        }
        for (m, r) in &laid.loose {
            self.live.place(r.x0, r.y0, r.x1, r.y1, m.0);
        }
        self.hold = Ledger { on: true, ..Ledger::default() };
        true
    }

    /// The hold since the layout, as numbers: detaches run, bodies made, ground pixels that fell, of them into bodies,
    /// their mass as ground kg, of it into bodies; grains placed, their mass as the ground they came from kg, grains
    /// refused; pixels searched, searches left undecided; then the bodies made still in the world and their mass kg
    /// now, and the bodies of any kind in the world.
    pub fn hold_ledger(&self) -> Vec<f64> {
        let h = &self.hold;
        let (mut alive, mut alive_kg) = (0u32, 0.0f64);
        for (b, _) in self.sim.bodies.iter().filter(|(b, _)| h.bodies.contains(&b.id)) {
            alive += 1;
            alive_kg += b.mass.mass_kg;
        }
        vec![
            f64::from(h.detaches),
            h.bodies.len() as f64,
            h.pixels as f64,
            h.body_px as f64,
            h.ground_kg,
            h.body_kg,
            h.loose as f64,
            h.loose_ground_kg,
            h.refused as f64,
            h.searched as f64,
            h.undecided as f64,
            f64::from(alive),
            alive_kg,
            self.sim.bodies.iter().count() as f64,
        ]
    }
}
