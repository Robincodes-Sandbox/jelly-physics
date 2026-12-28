//! Viewer binding for sandbox entities (ADR 0125). Puppets publish contact masks and collect impacts for jp-play.

use crate::{GpuView, strike::World};
use jp_base::{dmath, rng::random_u64};
use jp_bodies::PuppetMatter;
use jp_gpu::{BodyForces, EnvironmentRequest, Input};
use jp_play::entities::{self, BlobSpec, BodyStep, Brush, EntitiesSpec, Entity, Kind, Loads, Personality, RigidSurface, Shape, Skin, SkinSpec, Space, Surface};
use jp_play::{Kind as CellKind, Matter, cell};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

mod drawing;
mod terrain_cache;

use drawing::DrawPose;
use terrain_cache::TerrainCache;

const SKIN_TAG: u32 = 1 << 31;
const HEAT_EVERY_TICKS: u64 = 4;
const WET_SAMPLES: u32 = 16;
const COLOUR_SEED: u64 = 0x339d_658f_d2ae_ba17;
const COLOUR_PURPOSE: u32 = 1;

pub(crate) struct Cast {
    spec: BlobSpec,
    skin: SkinSpec,
    personalities: [Personality; 4],
    colours: [[u8; 3]; 6],
    sizes: [f32; 3],
    serial: u64,
    slots: Vec<Slot>,
    terrain_cache: TerrainCache,
}

struct Slot {
    id: u32,
    entity: Entity,
    spec: BlobSpec,
    colour: Option<[u8; 3]>,
    skin: Skin,
    immersion: f32,
    force_n: [f32; 2],
    last: DrawPose,
    ground_revision: u64,
}

/// The blobs as they stood when an undo step was taken.
pub(crate) struct KeptBlobs {
    serial: u64,
    rows: Vec<(Entity, BlobSpec, Option<[u8; 3]>, Skin, f32)>,
}

impl Cast {
    pub(crate) fn keep(&self) -> KeptBlobs {
        KeptBlobs { serial: self.serial, rows: self.slots.iter().map(|s| (s.entity.clone(), s.spec, s.colour, s.skin.clone(), s.immersion)).collect() }
    }

    pub fn new() -> Result<Self, JsError> {
        let spec = EntitiesSpec::builtin().map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Self {
            spec: spec.blob,
            skin: spec.skin,
            personalities: spec.personality,
            colours: spec.colours,
            sizes: spec.sizes,
            serial: 0,
            slots: Vec::with_capacity(entities::LIMIT),
            terrain_cache: TerrainCache::new(),
        })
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
        self.entities.serial = 0;
        for slot in self.entities.slots.drain(..) {
            self.sim.bodies.remove(slot.id);
            self.bodies.puppet_ns.remove(&slot.id);
        }
    }

    /// Puts kept blobs back where they were, over a world just loaded. They get new ids.
    pub(crate) fn return_blobs(&mut self, kept: &KeptBlobs) {
        let space = self.entity_space();
        let Some(backing) = self.sim.table.id("wood") else { return };
        for (entity, spec, colour, skin, immersion) in &kept.rows {
            let _ = self.stand_blob(entity.clone(), *spec, *colour, skin.clone(), *immersion, space, backing.0);
        }
        self.entities.serial = kept.serial;
    }

    #[allow(clippy::too_many_arguments, reason = "one blob's row and the space it stands in")]
    fn stand_blob(&mut self, entity: Entity, spec: BlobSpec, colour: Option<[u8; 3]>, skin: Skin, immersion: f32, space: Space, backing: u16) -> Option<u32> {
        let last = DrawPose::new(&entity, &skin, self.entities.skin, colour);
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let (mask, colours, origin) = last.raster(spec, space, backing, &world);
        let room = spec.mass_kg(space) * spec.max_speed(space);
        let id = self.sim.bodies.add_puppet(&self.sim.table, &self.sim.settings, mask, colours, origin, room)?;
        self.sim.bodies.set_puppet_matter(id, mobility(spec, space, entity.spin_rad_s));
        self.entities.slots.push(Slot { id, entity, spec, colour, skin, immersion, force_n: [0.0; 2], last, ground_revision: self.sim.world.revision() });
        Some(id)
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
        let skin = self.entities.skin;
        let brush = input.push.then(|| {
            let (x, y) = self.live.to_world(input.x, input.y);
            Brush { centre_px: [x / space.pixel_m, y / space.pixel_m], radius_px: self.live.push_radius_m() / space.pixel_m }
        });
        let Some(backing) = self.sim.table.id("wood") else { return };
        let mut loads = [Loads::default(); entities::LIMIT];
        let mut count = 0;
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
            slot.immersion = immersion(&world, slot.entity.centre_px, slot.spec.radius_px(space));
            slot.skin.step(skin, slot.immersion, space.dt_s);
            loads[count] = Loads { impulse_ns: impulse, angular_impulse_n_m_s: angular_impulse, brush, immersion: slot.immersion, burning: slot.skin.burning };
            count += 1;
            true
        });
        let mut reactions = Vec::new();
        {
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            let mut inputs = self.entities.slots.iter_mut().zip(loads);
            let mut cast: [_; entities::LIMIT] =
                std::array::from_fn(|_| inputs.next().map(|(slot, loads)| BodyStep { entity: &mut slot.entity, spec: slot.spec, loads }));
            let mut cache = RefCell::new(&mut self.entities.terrain_cache);
            cache.get_mut().begin_tick();
            entities::step_cast_with_reactions(&mut cast[..count], space, |x, y| cache.borrow_mut().at(x, y, &world), |reaction| reactions.push(reaction));
        }
        for reaction in reactions {
            let at_m = reaction.at_px.map(|p| p * space.pixel_m);
            if self.sim.bodies.impulse_at(reaction.id, at_m, reaction.impulse_ns).is_some() {
                self.props.note_contact(reaction.id, reaction.impulse_ns[0].hypot(reaction.impulse_ns[1]) / space.dt_s);
            }
        }
        let width = self.sensed.w as f32;
        self.entities.slots.retain(|slot| {
            let [x, y] = slot.entity.centre_px;
            let span = slot.spec.radius_px(space) / (1.0 - slot.entity.squash);
            if y + span < 0.0 || x + span < 0.0 || x - span > width {
                self.sim.bodies.remove(slot.id);
                self.bodies.puppet_ns.remove(&slot.id);
                return false;
            }
            true
        });
        for slot in &mut self.entities.slots {
            let was_visible = self.sim.bodies.mask_visible(slot.id);
            self.sim.bodies.set_puppet_visible(slot.id, !slot.entity.buried);
            if slot.entity.buried {
                continue;
            }
            let spec = slot.spec;
            let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            let pose = DrawPose::new(&slot.entity, &slot.skin, skin, slot.colour);
            let ground_revision = world.sim.world.revision();
            if !was_visible || pose != slot.last || ground_revision != slot.ground_revision {
                let (mask, colours, origin) = pose.raster(spec, space, backing.0, &world);
                if self.sim.bodies.pose_puppet(&self.sim.table, &self.sim.settings, slot.id, mask, colours, origin, slot.entity.velocity_m_s) {
                    slot.last = pose;
                    slot.ground_revision = ground_revision;
                }
            } else {
                self.sim.bodies.set_puppet_velocity(&self.sim.settings, slot.id, slot.entity.velocity_m_s);
            }
            self.sim.bodies.set_puppet_matter(slot.id, mobility(spec, space, slot.entity.spin_rad_s));
        }
        self.entity_heat(space);
    }

    fn entity_heat(&mut self, space: Space) {
        let slots = &self.entities.slots;
        let skin = self.entities.skin;
        // The fire brush has one emitter. Cycle it over burning blobs to keep emission bounded.
        if let Some(slot) = slots.get(self.ticks as usize % slots.len().max(1)).filter(|s| s.skin.burning && !s.entity.buried) {
            let [x, y] = slot.entity.centre_px;
            let radius = slot.spec.radius_px(space);
            self.live.light_world(x, y + 0.68 * radius, 0.68 * radius);
        }
        if slots.is_empty() || !self.live.heat_active() || self.live.environment_busy() || !self.ticks.is_multiple_of(HEAT_EVERY_TICKS) {
            return;
        }
        let mut requests = [EnvironmentRequest::default(); entities::LIMIT];
        let dt = space.dt_s * HEAT_EVERY_TICKS as f32;
        for (r, slot) in requests.iter_mut().zip(slots) {
            let spec = slot.spec;
            let radius = spec.radius_m(space) + 1.75 * space.pixel_m;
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
        if let Some(p) = &mut self.player {
            p.state.ignite([x, y], tool_radius_px);
        }
        let space = self.entity_space();
        for slot in &mut self.entities.slots {
            let reach = tool_radius_px + slot.spec.radius_px(space);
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
        self.player.is_some() || !self.robots.is_empty() || self.carried.busy() || !self.entities.slots.is_empty()
    }

    /// How many blobs there are.
    pub fn entity_count(&self) -> usize {
        self.entities.slots.len()
    }

    /// Put a blob's centre in empty space at world pixel (x, y), with y up. None if occupied or at capacity.
    pub fn spawn_blob(&mut self, x: f32, y: f32) -> Option<u32> {
        self.place_blob(x, y, self.entities.spec, None)
    }

    /// Place an individual. Size is 0 small, 1 medium or 2 large; palette is 0 green, 1 varied.
    pub fn spawn_blob_variant(&mut self, x: f32, y: f32, size: u8, palette: u8) -> Option<u32> {
        self.spawn_blob_shape(x, y, size, palette, 0, None)
    }

    /// Place an individual with circle, cube, triangle or pentagon outline (0 through 3).
    pub fn spawn_blob_shape(&mut self, x: f32, y: f32, size: u8, palette: u8, shape: u8, pressure: Option<f32>) -> Option<u32> {
        let shape = Shape::from_index(shape)?;
        if palette > 1 {
            return None;
        }
        let types = &self.entities;
        let serial = types.serial;
        let size = *types.sizes.get(usize::from(size))?;
        let personality = types.personalities[serial as usize % types.personalities.len()];
        let colour = (palette == 1).then(|| {
            let n = types.colours.len() as u64;
            let draw = random_u64(COLOUR_SEED, serial / n, 0, COLOUR_PURPOSE);
            // Each sequence walks the palette from a different start, without adjacent repeats within the group.
            let stride = if draw & 1 == 0 { 1 } else { n - 1 };
            types.colours[((draw % n + stride * (serial % n)) % n) as usize]
        });
        let spec = types.spec.varied(size, personality).with_shape(shape);
        // Omitted by recordings made before the placement slider.
        let spec = if let Some(p) = pressure { spec.pressurized(p)? } else { spec };
        let id = self.place_blob(x, y, spec, colour)?;
        self.entities.serial += 1;
        Some(id)
    }
}

impl GpuView {
    fn place_blob(&mut self, x: f32, y: f32, spec: BlobSpec, colour: Option<[u8; 3]>) -> Option<u32> {
        if !self.entities_supported() || self.entities.slots.len() >= entities::LIMIT {
            return None;
        }
        let space = self.entity_space();
        let backing = self.sim.table.id("wood")?;
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        let (w, h) = world.size();
        if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
            return None;
        }
        let r = spec.radius_px(space);
        if self.entities.slots.iter().any(|s| (x - s.entity.centre_px[0]).hypot(y - s.entity.centre_px[1]) < r + s.spec.radius_px(space)) {
            return None;
        }
        let entity = Entity::spawn(Kind::Blob, [x, y], spec, space, |x, y| surface(&world, x, y))?;
        let skin = Skin::new(self.entities.skin);
        self.stand_blob(entity, spec, colour, skin, 0.0, space, backing.0)
    }
}

#[wasm_bindgen]
impl GpuView {
    pub fn entity_shape(&self, id: u32) -> Option<u8> {
        self.entities.slots.iter().find(|s| s.id == id).map(|s| s.spec.shape().index())
    }

    /// Version 1 profile: density kg/m³, bounce, hop height in radii, social drive, swimming and RGB.
    pub fn entity_profile_v1(&self, id: u32) -> Vec<f32> {
        let Some(s) = self.entities.slots.iter().find(|s| s.id == id) else { return Vec::new() };
        let rgb = s.colour.unwrap_or([143, 222, 86]).map(f32::from);
        vec![s.spec.density(), s.spec.bounce(), s.spec.hop_height(), s.spec.social(), f32::from(u8::from(s.entity.swimming)), rgb[0], rgb[1], rgb[2]]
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
            slot.spec.radius_px(self.entity_space()),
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
    PuppetMatter { depth: jp_materials::BodyDepth::Full, mass_kg: spec.mass_kg(space), inertia_kg_m2: spec.inertia_kg_m2(space), spin_rad_s }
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

fn surface(world: &World<'_>, x: i32, y: i32) -> Option<Surface> {
    surface_among(world, x, y, world.sim.bodies.iter(), true)
}

pub(crate) fn surface_among<'a>(
    world: &World<'_>,
    x: i32,
    y: i32,
    bodies: impl Iterator<Item = (&'a jp_bodies::Body, jp_bodies::Pose)>,
    grains: bool,
) -> Option<Surface> {
    let (w, h) = world.size();
    if x < 0 || y < 0 || x >= w || y >= h {
        return None;
    }
    let pixel = world.at(x, y);
    if pixel.kind.solid() && (grains || pixel.kind != CellKind::Grains) {
        return Some(material_surface(world, pixel.material, pixel.kind == CellKind::Grains));
    }
    let s = world.pixel_m();
    let (wx, wy) = ((x as f32 + 0.5) * s, (y as f32 + 0.5) * s);
    for (body, pose) in bodies {
        let (dx, dy) = (wx - pose.x_m, wy - pose.y_m);
        let u = ((dx * pose.cos + dy * pose.sin) / s).floor() as i32;
        let v = ((-dx * pose.sin + dy * pose.cos) / s).floor() as i32;
        let material = body.mask.at(u, v);
        if material == 0 || !world.sim.bodies.mask_visible(body.id) {
            continue;
        }
        let exposed = world.sim.bodies.exposed_surface(body.id);
        if world.sim.bodies.is_puppet(body.id) && !exposed {
            continue;
        }
        let mut surface = material_surface(world, material, false);
        if (!body.driven() || exposed) && !world.sim.bodies.pinned_fixed(body.id) {
            let [cx, cy] = body.mass.com_m.map(|x| x as f32);
            surface.rigid = Some(RigidSurface {
                id: body.id,
                centre_px: [(pose.x_m + cx * pose.cos - cy * pose.sin) / s, (pose.y_m + cx * pose.sin + cy * pose.cos) / s],
                // Gelatin publishes continuous side motion. Its raster origin
                // jumps whole pixels when the contour changes shape.
                velocity_m_s: world.sim.bodies.puppet_velocity(body.id).unwrap_or([pose.vx_m_s, pose.vy_m_s]),
                spin_rad_s: world.sim.bodies.puppet_matter(body.id).map_or(pose.spin_rad_s, |q| q.spin_rad_s),
                inv_kg: (1.0 / body.mass.mass_kg) as f32,
                inv_kg_m2: (1.0 / body.mass.inertia_kg_m2) as f32,
            });
        }
        return Some(surface);
    }
    None
}

fn material_surface(world: &World<'_>, material: u16, support_only: bool) -> Surface {
    world.props(material).map_or(Surface { grip: 0.7, bounce: 0.3, support_only, rigid: None }, |p| Surface {
        grip: p.friction_mu.max(0.0),
        bounce: p.restitution,
        support_only,
        rigid: None,
    })
}
