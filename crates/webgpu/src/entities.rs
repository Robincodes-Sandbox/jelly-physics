//! Viewer binding for sandbox entities (ADR 0125). Puppets publish contact masks and collect impacts for jp-play.

use crate::{GpuView, character::covers, strike::World};
use jp_base::dmath;
use jp_bodies::PuppetMatter;
use jp_gpu::{BodyForces, EnvironmentRequest, Input};
use jp_play::entities::{self, BlobSpec, Brush, EntitiesSpec, Entity, Kind, Loads, Skin, SkinSpec, Space};
use jp_play::{Kind as CellKind, Matter, cell};
use wasm_bindgen::prelude::*;

mod drawing;

use drawing::DrawPose;

const SKIN_TAG: u32 = 1 << 31;
const HEAT_EVERY_TICKS: u64 = 4;
const WET_SAMPLES: u32 = 16;

pub(crate) struct Cast {
    spec: BlobSpec,
    skin: SkinSpec,
    slots: Vec<Slot>,
}

struct Slot {
    id: u32,
    entity: Entity,
    skin: Skin,
    immersion: f32,
    force_n: [f32; 2],
    last: DrawPose,
}

impl Cast {
    pub fn new() -> Result<Self, JsError> {
        let spec = EntitiesSpec::builtin().map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Self { spec: spec.blob, skin: spec.skin, slots: Vec::with_capacity(entities::LIMIT) })
    }

    pub(crate) fn receive_heat(&mut self, reply: EnvironmentRequest) -> bool {
        if reply.id & SKIN_TAG == 0 {
            return false;
        }
        let id = reply.id ^ SKIN_TAG;
        if let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) {
            slot.skin.exchange(reply.reply[0], reply.capacity_j_k);
            return true;
        }
        false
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

    pub(crate) fn step_entities(&mut self, input: &Input, forces: &[BodyForces]) {
        if self.entities.slots.is_empty() {
            return;
        }
        let space = self.entity_space();
        let spec = self.entities.spec;
        let skin = self.entities.skin;
        let brush = input.push.then(|| {
            let (x, y) = self.live.to_world(input.x, input.y);
            Brush { centre_px: [x / space.pixel_m, y / space.pixel_m], radius_px: self.live.push_radius_m() / space.pixel_m }
        });
        let Some(backing) = self.sim.table.id("wood") else { return };
        self.entities.slots.retain_mut(|slot| {
            let Some(mut impulse) = self.sim.bodies.take_puppet(slot.id) else { return false };
            let mut angular_impulse = 0.0;
            slot.force_n = [0.0; 2];
            for (_, rows) in forces {
                if let Some((_, f)) = rows.iter().find(|(id, _)| *id == slot.id)
                    && f[..3].iter().all(|v| v.is_finite())
                {
                    for i in 0..2 {
                        impulse[i] += f[i] * space.dt_s;
                        slot.force_n[i] += f[i];
                    }
                    angular_impulse += f[2] * space.dt_s;
                }
            }
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            slot.immersion = immersion(&world, slot.entity.centre_px, spec.radius_px(space));
            slot.skin.step(skin, slot.immersion, space.dt_s);
            let loads = Loads { impulse_ns: impulse, angular_impulse_n_m_s: angular_impulse, brush, immersion: slot.immersion, burning: slot.skin.burning };
            slot.entity.step(spec, space, loads, |x, y| surface(&world, x, y));
            let pose = DrawPose::new(&slot.entity, &slot.skin, skin);
            if pose != slot.last {
                let (mask, colours, origin) = pose.raster(spec, space, backing.0, &world);
                if self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, slot.id, mask, colours, origin, slot.entity.velocity_m_s) {
                    slot.last = pose;
                }
            }
            self.sim.bodies.set_puppet_matter(slot.id, mobility(spec, space, slot.entity.spin_rad_s));
            true
        });
        self.entity_heat(spec, space);
    }

    fn entity_heat(&mut self, spec: BlobSpec, space: Space) {
        let slots = &self.entities.slots;
        let skin = self.entities.skin;
        // The fire brush has one emitter. Cycle it over burning blobs to keep emission bounded.
        if let Some(slot) = slots.get(self.ticks as usize % slots.len().max(1)).filter(|s| s.skin.burning) {
            let [x, y] = slot.entity.centre_px;
            let radius = spec.radius_px(space);
            self.live.light_world(x, y + 0.68 * radius, 0.68 * radius);
        }
        if slots.is_empty() || !self.live.heat_active() || self.live.environment_busy() || !self.ticks.is_multiple_of(HEAT_EVERY_TICKS) {
            return;
        }
        let mut requests = [EnvironmentRequest::default(); entities::LIMIT];
        let dt = space.dt_s * HEAT_EVERY_TICKS as f32;
        let radius = spec.radius_m(space) + 1.75 * space.pixel_m;
        for (r, slot) in requests.iter_mut().zip(slots) {
            let [x_m, y_m] = slot.entity.centre_px.map(|p| p * space.pixel_m);
            *r = EnvironmentRequest {
                id: slot.id | SKIN_TAG,
                x_m,
                y_m,
                cos: 1.0,
                sin: 0.0,
                half_length_m: radius,
                half_width_m: radius,
                casing_k: slot.skin.temperature_k,
                capacity_j_k: skin.capacity_j_k(spec, space),
                conductance_dt_j_k: skin.conductance_w_k(spec, space) * dt,
                surface_area_dt_m2_s: skin.surface_m2(spec, space) * dt,
                reply: [0.0; 5],
            };
        }
        self.live.queue_environment(&requests[..slots.len()]);
    }

    pub(crate) fn ignite_entities_at(&mut self, x: f32, y: f32, width_px: u32) {
        let space = self.entity_space();
        let (x, y) = self.live.to_world(x, y);
        self.ignite_entities_world([x / space.pixel_m, y / space.pixel_m], (0.5 * width_px as f32).clamp(2.0, 28.0));
    }

    pub(crate) fn ignite_entities_world(&mut self, [x, y]: [f32; 2], tool_radius_px: f32) {
        let reach = tool_radius_px + self.entities.spec.radius_px(self.entity_space());
        for slot in &mut self.entities.slots {
            let [cx, cy] = slot.entity.centre_px;
            if (x - cx).hypot(y - cy) <= reach {
                slot.skin.ignite(self.entities.skin, slot.immersion);
            }
        }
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
        let entity = Entity::spawn(Kind::Blob, [x, y], spec, space, |x, y| surface(&world, x, y))?;
        let skin = Skin::new(self.entities.skin);
        let last = DrawPose::new(&entity, &skin, self.entities.skin);
        let (mask, colours, origin) = last.raster(spec, space, backing.0, &world);
        let room = spec.mass_kg(space) * spec.max_speed(space);
        let id = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, origin, room)?;
        self.sim.bodies.set_puppet_matter(id, mobility(spec, space, entity.spin_rad_s));
        self.entities.slots.push(Slot { id, entity, skin, immersion: 0.0, force_n: [0.0; 2], last });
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
    /// Version 1 medium probe: immersion, skin °C, burning, fuel s, measured force N (x, y), squash normal (x, y).
    pub fn entity_medium_v1(&self, id: u32) -> Vec<f32> {
        let Some(slot) = self.entities.slots.iter().find(|s| s.id == id) else { return Vec::new() };
        vec![
            slot.immersion,
            slot.skin.temperature_k - 273.15,
            f32::from(u8::from(slot.skin.burning)),
            slot.skin.fuel_s,
            slot.force_n[0],
            slot.force_n[1],
            slot.entity.squash_normal[0],
            slot.entity.squash_normal[1],
        ]
    }
}

fn mobility(spec: BlobSpec, space: Space, spin_rad_s: f32) -> PuppetMatter {
    PuppetMatter { mass_kg: spec.mass_kg(space), inertia_kg_m2: spec.inertia_kg_m2(space), spin_rad_s }
}

fn immersion(world: &World<'_>, [x, y]: [f32; 2], radius: f32) -> f32 {
    let mut wet = 0;
    for i in 0..WET_SAMPLES {
        let a = core::f32::consts::TAU * i as f32 / WET_SAMPLES as f32;
        let (sin, cos) = dmath::sin_cos(a);
        // A moving body can evacuate its nearest cells between particle readbacks.
        if [0.9, 2.4].into_iter().any(|pad| {
            let r = radius + pad;
            cell(world, (x + r * cos).floor() as i32, (y + r * sin).floor() as i32).kind == CellKind::Liquid
        }) {
            wet += 1;
        }
    }
    wet as f32 / WET_SAMPLES as f32
}

fn surface(world: &World<'_>, x: i32, y: i32) -> Option<f32> {
    let pixel = cell(world, x, y);
    if pixel.kind.solid() {
        return Some(world.props(pixel.material).map_or(0.7, |p| p.friction_mu.max(0.0)));
    }
    let s = world.pixel_m();
    let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
    for (body, pose) in world.sim.bodies.iter() {
        if world.sim.bodies.is_puppet(body.id) || !covers(&pose, &body.mask, s, wx, wy) {
            continue;
        }
        let (dx, dy) = (wx - pose.x_m, wy - pose.y_m);
        let u = ((dx * pose.cos + dy * pose.sin) / s).floor() as i32;
        let v = ((-dx * pose.sin + dy * pose.cos) / s).floor() as i32;
        return Some(world.props(body.mask.at(u, v)).map_or(0.7, |p| p.friction_mu.max(0.0)));
    }
    None
}
