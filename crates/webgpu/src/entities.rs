//! Viewer binding for sandbox entities (ADR 0125). Puppets publish contact masks and collect impacts for jp-play.

use crate::{GpuView, character::covers, strike::World};
use jp_base::dmath;
use jp_bodies::{KG_PER_UNIT, Mask};
use jp_gpu::Input;
use jp_play::entities::{self, BlobSpec, Brush, EntitiesSpec, Entity, Kind, Space};
use jp_play::{Matter, cell};
use wasm_bindgen::prelude::*;

pub(crate) struct Cast {
    spec: BlobSpec,
    slots: Vec<Slot>,
}

struct Slot {
    id: u32,
    entity: Entity,
    last: DrawPose,
}

#[derive(PartialEq)]
struct DrawPose {
    centre_px: [f32; 2],
    squash: f32,
    angle_rad: f32,
    velocity_m_s: [f32; 2],
}

impl Cast {
    pub fn new() -> Result<Self, JsError> {
        let spec = EntitiesSpec::builtin().map_err(|e| JsError::new(&e.to_string()))?.blob;
        Ok(Self { spec, slots: Vec::with_capacity(entities::LIMIT) })
    }
}

impl GpuView {
    pub(crate) fn clear_entities(&mut self) {
        for slot in self.entities.slots.drain(..) {
            self.sim.bodies.take_puppet(slot.id);
            self.bodies.puppet_ns.remove(&slot.id);
        }
    }

    fn entity_space(&self) -> Space {
        let settings = &self.sim.settings;
        Space { pixel_m: settings.pixel_size_m, scale: jp_play::world_scale_of(settings.play_pixel_m), gravity_m_s2: settings.gravity_m_s2, dt_s: self.tick_s }
    }

    pub(crate) fn step_entities(&mut self, input: &Input) {
        if self.entities.slots.is_empty() {
            return;
        }
        let space = self.entity_space();
        let spec = self.entities.spec;
        let brush = input.push.then(|| {
            let (x, y) = self.live.to_world(input.x, input.y);
            Brush { centre_px: [x / space.pixel_m, y / space.pixel_m], radius_px: self.live.push_radius_m() / space.pixel_m }
        });
        let Some(backing) = self.sim.table.id("wood") else { return };
        self.entities.slots.retain_mut(|slot| {
            let Some(mut impulse) = self.sim.bodies.take_puppet(slot.id) else { return false };
            if let Some(pushes) = self.bodies.puppet_ns.remove(&slot.id) {
                let limit = spec.mass_kg(space) * space.gravity_m_s2 * space.dt_s;
                let mut pressure = [0.0; 2];
                for (_, j) in pushes {
                    for (sum, j) in pressure.iter_mut().zip(j) {
                        *sum += j;
                    }
                }
                for (total, p) in impulse.iter_mut().zip(pressure) {
                    *total += p.clamp(-limit, limit);
                }
            }
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            slot.entity.step(spec, space, impulse, brush, |x, y| solid(&world, x, y));
            let pose = DrawPose::from(&slot.entity);
            if pose != slot.last {
                let (mask, colours, origin) = pose.raster(slot.entity.kind, spec, space, backing.0, &world);
                if self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, slot.id, mask, colours, origin, pose.velocity_m_s) {
                    slot.last = pose;
                }
            }
            true
        });
    }
}

#[wasm_bindgen]
impl GpuView {
    /// The entity layer runs on the 2D viewer's single terrain grid.
    pub fn entities_supported(&self) -> bool {
        self.live.flats().0 == 1
    }

    pub fn entities_active(&self) -> bool {
        !self.entities.slots.is_empty()
    }

    /// Put a blob's centre in empty space at world pixel (x, y), with y up. None if occupied or at capacity.
    pub fn spawn_blob(&mut self, x: f32, y: f32) -> Option<u32> {
        if !self.entities_supported() || self.entities.slots.len() >= entities::LIMIT {
            return None;
        }
        let spec = self.entities.spec;
        let space = self.entity_space();
        let backing = self.sim.table.id("wood")?;
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let (w, h) = world.size();
        if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
            return None;
        }
        let r = spec.radius_px(space);
        if self.entities.slots.iter().any(|s| (x - s.entity.centre_px[0]).hypot(y - s.entity.centre_px[1]) < 2.0 * r) {
            return None;
        }
        let entity = Entity::spawn(Kind::Blob, [x, y], spec, space, |x, y| solid(&world, x, y))?;
        let last = DrawPose::from(&entity);
        let (mask, colours, origin) = last.raster(entity.kind, spec, space, backing.0, &world);
        let room = spec.mass_kg(space) * spec.max_speed(space);
        let id = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, origin, room)?;
        self.entities.slots.push(Slot { id, entity, last });
        Some(id)
    }

    /// Version 1 probe row: centre px (x, y), velocity m/s (x, y), radius px, angle rad, squash, grounded (0 or 1).
    pub fn entity_pose_v1(&self, id: u32) -> Vec<f32> {
        let Some(slot) = self.entities.slots.iter().find(|s| s.id == id) else { return Vec::new() };
        let e = &slot.entity;
        vec![
            e.centre_px[0],
            e.centre_px[1],
            e.velocity_m_s[0],
            e.velocity_m_s[1],
            self.entities.spec.radius_px(self.entity_space()),
            e.angle_rad,
            e.squash,
            f32::from(u8::from(e.grounded)),
        ]
    }
}

fn solid(world: &World<'_>, x: i32, y: i32) -> bool {
    if cell(world, x, y).kind.solid() {
        return true;
    }
    let s = world.pixel_m();
    let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
    world.sim.bodies.iter().any(|(b, p)| !world.sim.bodies.is_puppet(b.id) && covers(&p, &b.mask, s, wx, wy))
}

impl From<&Entity> for DrawPose {
    fn from(e: &Entity) -> Self {
        // The body stamp is rasterized. Quantize the pose finely enough to keep its pixels steady at rest.
        Self {
            centre_px: e.centre_px.map(|v| (v * 8.0).round() / 8.0),
            squash: (e.squash * 64.0).round() / 64.0,
            angle_rad: (e.angle_rad * 32.0).round() / 32.0,
            velocity_m_s: e.velocity_m_s,
        }
    }
}

type Stamp = (Mask, Vec<Option<[u8; 3]>>, [f32; 2]);

impl DrawPose {
    fn raster(&self, kind: Kind, spec: BlobSpec, space: Space, material: u16, world: &World<'_>) -> Stamp {
        let r = spec.radius_px(space);
        let [x, y] = self.centre_px;
        let height = 1.0 - self.squash;
        let width = 1.0 / height;
        let x0 = (x - r * width).floor() as i32;
        let y0 = (y - r).floor() as i32;
        let w = (x + r * width).ceil() as i32 - x0;
        let h = (y + r * (1.0 - 2.0 * self.squash)).ceil() as i32 - y0;
        let n = (w * h) as usize;
        let (sin, cos) = dmath::sin_cos(self.angle_rad);
        let mut materials = vec![0; n];
        let mut colours = vec![None; n];
        let mut count = 0;
        for row in 0..h {
            for col in 0..w {
                let (wx, wy) = (x0 + col, y0 + row);
                let u = (wx as f32 + 0.5 - x) / (r * width);
                let v = (wy as f32 + 0.5 - y + r * self.squash) / (r * height);
                if u * u + v * v >= 1.0 || solid(world, wx, wy) {
                    continue;
                }
                let i = (row * w + col) as usize;
                materials[i] = material;
                colours[i] = Some(match kind {
                    Kind::Blob => blob_colour(u, v, sin, cos),
                });
                count += 1;
            }
        }
        let mut units = vec![0; n];
        let total = (f64::from(spec.mass_kg(space)) / KG_PER_UNIT).round() as u64;
        if let Some(each) = total.checked_div(count) {
            let mut extra = total % count;
            for (units, &m) in units.iter_mut().zip(&materials) {
                if m != 0 {
                    *units = each + u64::from(extra > 0);
                    extra = extra.saturating_sub(1);
                }
            }
        }
        (Mask { w, h, material: materials, seed: vec![0; n], units: Some(units) }, colours, [x0 as f32 * space.pixel_m, y0 as f32 * space.pixel_m])
    }
}

// A green gel dome with one eye on its skin. The dome's highlight stays in world light as the eye rolls with it.
fn blob_colour(u: f32, v: f32, sin: f32, cos: f32) -> [u8; 3] {
    let (ex, ey) = (u * cos + v * sin - 0.2, v * cos - u * sin - 0.05);
    if (ex - 0.06).powi(2) + ey.powi(2) < 0.15_f32.powi(2) {
        if (ex - 0.02).powi(2) + (ey - 0.06).powi(2) < 0.055_f32.powi(2) {
            return [247, 255, 235];
        }
        return [13, 33, 26];
    }
    if (ex / 0.34).powi(2) + (ey / 0.29).powi(2) < 1.0 {
        return [227, 248, 175];
    }
    let shade = (0.45 + 0.55 * dmath::sqrt(1.0 - u * u - v * v) + 0.24 * (v - u)).clamp(0.0, 1.0);
    let gleam = (1.0 - ((u + 0.35) / 0.31).powi(2) - ((v - 0.58) / 0.15).powi(2)).max(0.0);
    [(25.0 + 98.0 * shade + 125.0 * gleam) as u8, (72.0 + 145.0 * shade + 38.0 * gleam) as u8, (40.0 + 48.0 * shade + 112.0 * gleam) as u8]
}
