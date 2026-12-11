//! The sandbox's enclosing terrain. The eraser and the Load menu can remove it.

use crate::{GpuView, strike};
use jp_scene::scenes::{WALL, sandbox_density_at};
use jp_sim::{PixelRect, Sim};
use wasm_bindgen::prelude::*;

pub(crate) const NAME: &str = "sandbox boundary";

fn strips(sim: &Sim, w: i32, h: i32) -> [PixelRect; 3] {
    let wall = (WALL * sandbox_density_at(sim.settings.pixel_size_m, sim.settings.play_pixel_m)).min(w / 2).min(h);
    [PixelRect { x0: 0, y0: 0, x1: w, y1: wall }, PixelRect { x0: 0, y0: wall, x1: wall, y1: h }, PixelRect { x0: w - wall, y0: wall, x1: w, y1: h }]
}

pub(crate) fn protect(sim: &mut Sim, w: i32, h: i32) {
    let (Some(rock), Some(boundary)) = (sim.table.id("rock"), sim.table.id(NAME)) else { return };
    for r in strips(sim, w, h) {
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                let mut pixel = sim.world.pixel(x, y);
                if pixel.material == rock {
                    pixel.material = boundary;
                    sim.world.set_pixel(x, y, pixel);
                }
            }
        }
    }
}

#[wasm_bindgen]
impl GpuView {
    pub fn remove_walls(&mut self) -> u32 {
        if !self.entities_supported() {
            return 0;
        }
        let Some(boundary) = self.sim.table.id(NAME) else { return 0 };
        let mut removed = 0;
        for r in strips(&self.sim, self.sensed.w, self.sensed.h) {
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    if self.sim.world.material_at(x, y) == boundary {
                        self.sim.erase_ground(PixelRect { x0: x, y0: y, x1: x + 1, y1: y + 1 });
                        removed += 1;
                    }
                }
            }
            strike::ground(&self.sim, &mut self.live, r.x0, r.y0, r.x1, r.y1);
            self.vessels.clear_rect(r.x0, r.y0, r.x1, r.y1);
        }
        removed
    }
}
