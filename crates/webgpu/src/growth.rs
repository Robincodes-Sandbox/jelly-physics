//! Growing colliders on the live matter grid. Roots add shear strength without stamping out soil particles.

use crate::{GpuView, strike::Sensed};
use jp_bodies::{Mask, Path};
use jp_sim::growth::{MATURE, Plant, STAGE_S};
use wasm_bindgen::prelude::*;

const LIMIT: usize = 16;
const SNAP_RECORD: usize = 12;
const INSPECT_TICKS: u64 = 12;

#[derive(Clone, Copy)]
struct Planting {
    kind: Plant,
    x: i32,
    y: i32,
    stage: u8,
    body: u32,
    next: u64,
    burning: bool,
}

#[derive(Default)]
pub(crate) struct Growth {
    plants: Vec<Planting>,
    /// At most one plant request waiting for a current particle image.
    pending: Option<(Plant, i32, i32, u64)>,
}

impl Sensed {
    pub(super) fn plant_material(&self, x: i32, y: i32) -> u16 {
        self.pixel(x, y).map_or(0, |i| self.loose[i])
    }
}

#[wasm_bindgen]
impl GpuView {
    /// At the cursor, plant a tree (0), grass (1), or drop a rock pillar (2).
    pub fn place_growth(&mut self, kind: u8, x: f32, y: f32) -> bool {
        let (x, y) = self.live.to_world_px(x, y);
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        self.place_growth_world(kind, x.floor() as i32, y.floor() as i32)
    }

    pub fn place_growth_world(&mut self, kind: u8, x: i32, y: i32) -> bool {
        let (w, h) = (self.sensed.w, self.sensed.h);
        if x <= 0 || x >= w - 1 || y <= 0 || y >= h - 1 || self.sim.bodies.iter().count() >= jp_gpu::MAX_BODIES - 1 {
            return false;
        }
        let d = self.growth_density();
        if kind == 2 {
            let (w, h) = (8 * d, 26 * d);
            let x0 = x - w / 2;
            if x0 < 0 || x0 + w > self.sensed.w || y + h > self.sensed.h {
                return false;
            }
            let Some(rock) = self.sim.table.id("rock") else { return false };
            let mut stone = vec![true; (w * h) as usize];
            for j in 3 * d..h - 3 * d {
                for i in 0..d {
                    stone[(j * w + i) as usize] = false;
                    stone[((j + 1) * w - 1 - i) as usize] = false;
                }
            }
            if (0..h).any(|j| (0..w).any(|i| stone[(j * w + i) as usize] && self.sim.world.pixel(x0 + i, y + j).material.0 != 0)) {
                return false;
            }
            return self.sim.add_shape(rock, x0, y, w, h, &stone).is_some();
        }

        let kind = match kind {
            0 => Plant::Tree,
            1 => Plant::Grass,
            _ => return false,
        };
        if self.growth.plants.len() >= LIMIT {
            return false;
        }
        if let Some(ground) = self.growth_surface(x, y, false) {
            return self.start_plant(kind, x, ground);
        }
        if self.live.particles() == 0 {
            return false;
        }
        self.growth.pending = Some((kind, x, y, self.ticks));
        true
    }

    /// Loose-ground planting requests a particle copy only while this is true.
    pub fn growth_needs_sense(&self) -> bool {
        self.growth.pending.is_some()
    }

    /// Plant count, burning count, and total growth stage. Used by the viewer's deterministic checks.
    pub fn growth_state(&self) -> Vec<u32> {
        let plants = &self.growth.plants;
        vec![plants.len() as u32, plants.iter().filter(|p| p.burning).count() as u32, plants.iter().map(|p| u32::from(p.stage)).sum()]
    }
}

impl GpuView {
    fn growth_density(&self) -> i32 {
        jp_scene::scenes::sandbox_density_at(self.sim.settings.pixel_size_m, self.sim.settings.play_pixel_m)
    }

    fn growth_delay(&self) -> u64 {
        (STAGE_S / self.tick_s).round().max(1.0) as u64
    }

    fn growth_surface(&self, x: i32, y: i32, loose: bool) -> Option<i32> {
        let d = self.growth_density();
        let soil = |id| {
            self.sim
                .table
                .get(jp_materials::MaterialId(id))
                .is_some_and(|m| matches!(m.name.as_str(), "soil" | "loose soil" | "packed soil" | "loam" | "sod" | "turf"))
        };
        let material = |y| {
            let fixed = self.sim.world.pixel(x, y).material.0;
            if fixed == 0 && loose { self.sensed.plant_material(x, y) } else { fixed }
        };
        let lo = (y - 6 * d).max(0);
        let hi = (y + 2 * d).min(self.sensed.h - 2);
        ((lo..=hi).rev()).find(|&yy| soil(material(yy)) && material(yy + 1) == 0).map(|yy| yy + 1)
    }

    pub(super) fn finish_plant_request(&mut self, copy_tick: u64) {
        if let Some((kind, x, y, asked)) = self.growth.pending
            && copy_tick >= asked
        {
            self.growth.pending = None;
            if let Some(ground) = self.growth_surface(x, y, true) {
                self.start_plant(kind, x, ground);
            }
        }
    }

    fn start_plant(&mut self, kind: Plant, x: i32, y: i32) -> bool {
        let d = self.growth_density();
        let (w, h) = kind.size(MATURE);
        if self.growth.plants.len() >= LIMIT
            || x < (w + 1) * d
            || x + (w + 1) * d >= self.sensed.w
            || y + h * d >= self.sensed.h
            || self.growth.plants.iter().any(|p| (p.x - x).abs() < 4 * d && (p.y - y).abs() < 4 * d)
        {
            return false;
        }
        self.restore_plant(kind, x, y, 0, false, self.growth_delay())
    }

    fn restore_plant(&mut self, kind: Plant, x: i32, y: i32, stage: u8, burning: bool, remaining: u64) -> bool {
        let mut plant = Planting { kind, x, y, stage, body: 0, next: self.ticks.saturating_add(remaining), burning };
        let Some(body) = self.plant_body(plant) else { return false };
        plant.body = body;
        self.growth.plants.push(plant);
        self.upload_roots(plant);
        true
    }

    fn plant_body(&mut self, plant: Planting) -> Option<u32> {
        let d = self.growth_density();
        let (half, h) = plant.kind.size(plant.stage);
        let (x0, y0) = (plant.x - half * d, plant.y);
        let (w, h) = ((2 * half + 1) * d, h * d);
        let wood = self.sim.table.id("wood")?;
        let green = self.sim.table.id("sod")?;
        let seed_at = |x: i32, y: i32| jp_base::rng::random_u64(plant.x as u64, plant.y as u64, ((x as u64) << 32) | y as u64, 1) as u8;
        let variant = seed_at(plant.x, plant.y);
        let seed = |x, y| seed_at(x0 + x, y0 + y);
        let mut mask = Mask::filled(w, h, wood, seed);
        for y in 0..h {
            for x in 0..w {
                mask.material[(y * w + x) as usize] = if self.sim.world.pixel(x0 + x, y0 + y).material.0 != 0 {
                    0
                } else {
                    match plant.kind.pixel(x / d - half, y / d, plant.stage, variant) {
                        1 => wood.0,
                        2 => green.0,
                        _ => 0,
                    }
                };
            }
        }
        if !(0..w).any(|x| mask.at(x, 0) != 0) {
            return None;
        }
        let s = self.sim.settings.pixel_size_m;
        let path = Path::new([x0 as f32 * s, y0 as f32 * s], [0.0; 2], 1.0);
        self.sim.bodies.add_driven(&self.sim.table, &self.sim.settings, mask, path)
    }

    fn upload_roots(&mut self, changed: Planting) {
        let d = self.growth_density();
        let (w, h) = changed.kind.root_size(changed.stage);
        let (x0, y0) = self.live.cell_px(changed.x - w * d, changed.y - h * d);
        let x1 = changed.x + w * d;
        self.live.wake_rect_px([x0, y0, x1 + 2, changed.y]);
        let nearby: Vec<_> = self
            .growth
            .plants
            .iter()
            .filter(|p| {
                let (w, h) = p.kind.root_size(p.stage);
                !p.burning && p.x + w * d >= x0 && p.x - w * d <= x1 && p.y >= y0 && p.y - h * d <= changed.y
            })
            .collect();
        let mut row = Vec::with_capacity(((x1 - x0) / 2 + 1) as usize);
        for y in (y0..changed.y).step_by(2) {
            row.clear();
            for x in (x0..=x1).step_by(2) {
                let co = nearby
                    .iter()
                    .map(|p| {
                        let dx = (x + 1 - p.x) as f32 / d as f32;
                        let depth = (p.y - y - 1) as f32 / d as f32;
                        p.kind.cohesion_pa((dx, depth), p.stage)
                    })
                    .fold(0.0, f32::max);
                row.push(co);
            }
            self.live.matter.root_cohesion_row(x0, y, &row);
        }
    }

    pub(super) fn ignite_growth(&mut self, x: f32, y: f32, width: u32) {
        if self.growth.plants.is_empty() {
            return;
        }
        let (x, y) = self.live.to_world_px(x, y);
        let r = (width as f32 * 0.5).max(1.0);
        let s = self.sim.settings.pixel_size_m;
        let delay = self.growth_delay();
        for i in 0..self.growth.plants.len() {
            let p = self.growth.plants[i];
            if p.burning {
                continue;
            }
            let Some((body, pose)) = self.sim.bodies.get(p.body) else { continue };
            let bx = pose.x_m / s;
            let by = pose.y_m / s;
            let (x0, x1) = (((x - bx - r).floor() as i32).max(0), ((x - bx + r).ceil() as i32).min(body.mask.w));
            let (y0, y1) = (((y - by - r).floor() as i32).max(0), ((y - by + r).ceil() as i32).min(body.mask.h));
            let hits = (y0..y1).any(|j| (x0..x1).any(|i| body.mask.at(i, j) != 0 && (bx + i as f32 + 0.5 - x).hypot(by + j as f32 + 0.5 - y) <= r));
            if hits {
                self.growth.plants[i].burning = true;
                self.growth.plants[i].next = self.ticks + delay;
                self.upload_roots(p);
                self.live.light_world(x, y, r);
            }
        }
    }

    pub(super) fn step_growth(&mut self) {
        if self.growth.plants.is_empty() {
            return;
        }
        let d = self.growth_density();
        let s = self.sim.settings.pixel_size_m;
        let delay = self.growth_delay();
        for i in (0..self.growth.plants.len()).rev() {
            let p = self.growth.plants[i];
            let due = self.ticks >= p.next && (p.burning || p.stage < MATURE);
            if !due && !self.ticks.is_multiple_of(INSPECT_TICKS) {
                continue;
            }
            let intact = self.sim.bodies.get(p.body).is_some_and(|(b, _)| b.edits == 0);
            if !intact || (due && p.burning && p.stage == 0) {
                if intact {
                    self.sim.bodies.remove(p.body);
                } else if let Some((b, pose)) = self.sim.bodies.get(p.body) {
                    let cut = b.mask.clone();
                    self.sim.bodies.remove(p.body);
                    let id = self.sim.bodies.next_id();
                    self.sim.bodies.restore(&self.sim.table, &self.sim.settings, id, cut, pose);
                }
                self.growth.plants.remove(i);
                self.upload_roots(p);
            } else if due {
                let stage = if p.burning { p.stage - 1 } else { p.stage + 1 };
                let mut next = Planting { stage, next: self.ticks + delay, ..p };
                if let Some(body) = self.plant_body(next) {
                    next.body = body;
                    self.sim.bodies.remove(p.body);
                    self.growth.plants[i] = next;
                    if next.burning {
                        let y = p.y + p.kind.size(p.stage).1 * d * 2 / 3;
                        self.live.light_world(p.x as f32, y as f32, (3 * d) as f32);
                        self.live.puff(p.x as f32 * s, y as f32 * s, 3.0 * d as f32 * s, 0.0005, 0.0);
                    } else {
                        self.upload_roots(next);
                    }
                } else {
                    self.growth.plants[i].next = self.ticks + delay;
                }
            }
        }
    }

    pub(super) fn erase_growth(&mut self, rect: jp_sim::PixelRect) {
        if self.growth.plants.is_empty() {
            return;
        }
        let d = self.growth_density();
        let s = self.sim.settings.pixel_size_m;
        for i in (0..self.growth.plants.len()).rev() {
            let p = self.growth.plants[i];
            let collar = rect.x0 <= p.x && p.x < rect.x1 && rect.y0 <= p.y && rect.y1 >= p.y - d;
            let hit = self.sim.bodies.get(p.body).is_some_and(|(b, pose)| {
                let x = (pose.x_m / s).round() as i32;
                let y = (pose.y_m / s).round() as i32;
                let (x0, x1) = ((rect.x0.saturating_sub(x)).max(0), (rect.x1.saturating_sub(x)).min(b.mask.w));
                let (y0, y1) = ((rect.y0.saturating_sub(y)).max(0), (rect.y1.saturating_sub(y)).min(b.mask.h));
                (y0..y1).any(|j| (x0..x1).any(|i| b.mask.at(i, j) != 0))
            });
            if collar || hit {
                self.sim.bodies.remove(p.body);
                self.growth.plants.remove(i);
                self.upload_roots(p);
            }
        }
    }

    pub(super) fn clear_growth(&mut self) {
        self.growth.pending = None;
        while let Some(p) = self.growth.plants.pop() {
            self.sim.bodies.remove(p.body);
            self.upload_roots(p);
        }
    }

    pub(super) fn growth_snapshot(&self, out: &mut Vec<u8>) {
        for p in &self.growth.plants {
            if !self.sim.bodies.get(p.body).is_some_and(|(b, _)| b.edits == 0) {
                continue;
            }
            out.extend_from_slice(&[p.kind as u8, p.stage, u8::from(p.burning)]);
            out.extend_from_slice(&p.x.to_le_bytes());
            out.extend_from_slice(&p.y.to_le_bytes());
            out.push(p.next.saturating_sub(self.ticks).min(u64::from(u8::MAX)) as u8);
        }
    }

    pub(super) fn load_growth(&mut self, bytes: &[u8]) {
        for b in bytes.as_chunks::<SNAP_RECORD>().0.iter().take(LIMIT) {
            let kind = match b[0] {
                0 => Plant::Tree,
                1 => Plant::Grass,
                _ => continue,
            };
            let x = i32::from_le_bytes([b[3], b[4], b[5], b[6]]);
            let y = i32::from_le_bytes([b[7], b[8], b[9], b[10]]);
            let d = self.growth_density();
            let (w, h) = kind.size(MATURE);
            if x >= w * d && x < self.sensed.w - (w + 1) * d && y > 0 && y < self.sensed.h - h * d && b[1] <= MATURE {
                self.restore_plant(kind, x, y, b[1], b[2] != 0, u64::from(b[11]));
            }
        }
    }
}
