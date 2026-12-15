//! Square elastic chambers coupled to the live pressure solve by four independently loaded side masks.

mod raster;
mod snapshot;

pub(crate) use snapshot::{LEGACY_MAGIC as LEGACY_SNAPSHOT_MAGIC, MAGIC as SNAPSHOT_MAGIC};

use crate::{GpuView, character::covers, entities::surface_among, strike::World};
use jp_bodies::PuppetMatter;
use jp_gpu::{BodyForces, GELATIN_SLOTS, GelatinLook, Input};
use jp_materials::{Family, MaterialId};
use jp_play::Matter;
use jp_play::gelatin::{
    LiquidFlow, Membrane, NODES, OUTLINE_POINTS, Point, Slosh, Wall, add, average, bounded, contour, cross, dot, length, mix, mul, sub, unit,
};
use jp_sim::PixelRect;
use std::{cell::RefCell, collections::BTreeSet};
use wasm_bindgen::prelude::*;

pub(crate) const BACKING: &str = "gelatin membrane";
const LIQUID: &str = "jelly";
const LIMIT: usize = GELATIN_SLOTS;
const SIDES_PLAY_PX: [i32; 3] = [48, 72, 96];
const WALL_PLAY_PX: i32 = 2;
const MAX_DENSITY: i32 = 4;
const SIDES: usize = 4;
const SPILL_PER_TICK: u32 = 768;
const SPEED_M_S: f32 = 7.0;
const PRESSURE_RESPONSE_S: f32 = 0.15;
const BRUSH_ACCEL_M_S2: f32 = 34.0;

#[derive(Default)]
pub(crate) struct Gelatin {
    cubes: Vec<Cube>,
    bursts: u32,
    released: u32,
}

struct Cube {
    mesh: Membrane,
    ids: [u32; SIDES],
    fill: u16,
    fill_rows: i32,
    slot: u8,
    slosh: Slosh,
    flow: Option<LiquidFlow>,
    side_px: i32,
    wall_px: i32,
    // Rest-space cells are owned exactly once. After a tear, next is the first still held.
    tear: Option<usize>,
    next: u32,
    last_raster: [Point; NODES],
    ground_revision: Option<u64>,
    buried: bool,
    wet: f32,
    mask_response_s: f32,
    pressure: [Point; NODES],
}

#[derive(Clone, Copy)]
struct Materials {
    backing: u16,
    shell: u16,
    viscosity_m2_s: f32,
    kg: f32,
    pixel_m: f32,
}

impl Cube {
    fn new(mesh: Membrane, side_px: i32, wall_px: i32, fill: u16, slot: u8) -> Self {
        let inner = side_px - 2 * wall_px;
        let last_raster = raster::snapped(mesh.points);
        Self {
            mesh,
            fill,
            side_px,
            wall_px,
            slot,
            fill_rows: inner,
            slosh: Slosh::default(),
            flow: None,
            ids: [0; SIDES],
            tear: None,
            next: 0,
            last_raster,
            ground_revision: None,
            buried: false,
            wet: 0.,
            mask_response_s: 0.,
            pressure: [[0.; 2]; NODES],
        }
    }

    fn inner(&self) -> i32 {
        self.side_px - 2 * self.wall_px
    }

    fn fraction(&self) -> f32 {
        self.fill_rows as f32 / self.inner() as f32
    }

    fn parcels(&self) -> u32 {
        self.cells() - (self.inner() * (self.inner() - self.fill_rows)) as u32
    }

    fn update_flow(&mut self) {
        self.flow = Some(self.slosh.flow(&contour(&self.last_raster)));
    }

    fn fixed_cover(&self, ground: &jp_world::World, table: &jp_materials::Table) -> bool {
        let mut count = 0;
        for y in -2..=2 {
            for x in -2..=2 {
                let [x, y] = self.mesh.map([x as f32 * 0.36, y as f32 * 0.36]).map(|p| p.floor() as i32);
                let p = ground.pixel(x, y);
                count += usize::from(table.family(p.material) == Some(Family::Solid) || p.flags & jp_world::FLAG_ANCHORED != 0);
            }
        }
        count >= 15 || (self.buried && count >= 10)
    }

    fn cells(&self) -> u32 {
        (self.side_px * self.side_px) as u32
    }

    fn materials(&self, table: &jp_materials::Table, live: &jp_gpu::Live, pixel_m: f32) -> Option<Materials> {
        let shell = table.id(LIQUID)?.0;
        let backing = table.id(BACKING)?.0;
        let row = table.get(MaterialId(self.fill))?;
        if row.family != Family::Liquid {
            return None;
        }
        let fill_kg = live.particle_kg(self.fill)?.0;
        let shell_kg = live.particle_kg(shell)?.0;
        let core = f64::from(self.inner() * self.fill_rows);
        let kg = (core * fill_kg + (f64::from(self.parcels()) - core) * shell_kg) as f32;
        Some(Materials { backing, shell, viscosity_m2_s: row.viscosity_pa_s / row.density_kg_m3, kg, pixel_m })
    }

    fn remove_masks(&mut self, sim: &mut jp_sim::Sim) {
        for id in std::mem::take(&mut self.ids).into_iter().filter(|id| *id != 0) {
            sim.bodies.remove(id);
        }
    }

    fn register(&mut self, sim: &mut jp_sim::Sim, mats: Materials) -> bool {
        if sim.bodies.len() + SIDES > jp_gpu::MAX_BODIES {
            return false;
        }
        let points = raster::snapped(self.mesh.points);
        for (side, (mask, colours, origin)) in raster::stamps(points, self.wall_px, mats, self.mesh.strain).into_iter().enumerate() {
            let Some(id) = sim.bodies.add_puppet(&sim.table, &sim.settings, mask, colours, origin, mats.kg * SPEED_M_S / SIDES as f32) else {
                self.remove_masks(sim);
                return false;
            };
            self.ids[side] = id;
            sim.bodies.set_gelatin_slot(id, self.slot);
        }
        self.last_raster = points;
        self.update_flow();
        self.publish_motion(sim, mats);
        true
    }

    fn publish_motion(&self, sim: &mut jp_sim::Sim, mats: Materials) {
        let mass_kg = mats.kg / SIDES as f32;
        let inertia_kg_m2 = mass_kg * (self.mesh.half_px * mats.pixel_m).powi(2) / 3.;
        for (side, id) in self.ids.into_iter().enumerate() {
            let (a, b) = (side * 2, (side * 2 + 2) % NODES);
            let edge = sub(self.mesh.points[b], self.mesh.points[a]);
            let dv = sub(self.mesh.velocity[b], self.mesh.velocity[a]);
            let spin_rad_s = cross(edge, dv) / dot(edge, edge).max(1.);
            let v = mul(self.mesh.side_velocity(side), mats.pixel_m);
            sim.bodies.set_puppet_velocity(&sim.settings, id, v);
            sim.bodies.set_puppet_matter(id, PuppetMatter { depth: jp_materials::BodyDepth::HalfTall, mass_kg, inertia_kg_m2, spin_rad_s });
        }
    }

    fn publish(&mut self, sim: &mut jp_sim::Sim, mats: Materials) -> bool {
        let mut points = raster::snapped(self.mesh.points);
        // Hysteresis across a quarter-pixel boundary prevents an almost
        // stationary edge from displacing the same grid cells every tick.
        if self.wet > 0.5 {
            for (i, p) in points.iter_mut().enumerate() {
                for (k, v) in p.iter_mut().enumerate() {
                    if (self.mesh.points[i][k] - self.last_raster[i][k]).abs() < 0.25 {
                        *v = self.last_raster[i][k];
                    }
                }
            }
        }
        let moved = points != self.last_raster;
        if moved {
            for (side, (mask, colours, origin)) in raster::stamps(points, self.wall_px, mats, self.mesh.strain).into_iter().enumerate() {
                let id = self.ids[side];
                let v = mul(self.mesh.side_velocity(side), mats.pixel_m);
                let on = sim.bodies.pose_puppet(&sim.table, &sim.settings, id, mask, colours, origin, v);
                sim.bodies.set_puppet_visible(id, on);
            }
            self.last_raster = points;
        }
        self.publish_motion(sim, mats);
        moved
    }

    fn parcel(&self, mats: Materials) -> Option<(Point, u16)> {
        let side = self.side_px as u32;
        // Emit interleaved diagonal rows so the first solver tick sees both fill and torn membrane.
        let y = (self.next % side) as i32;
        let x = ((self.next / side + 7 * y as u32) % side) as i32;
        let f = |p| 2. * (p as f32 + 0.5) / self.side_px as f32 - 1.;
        let shell = [x, y].into_iter().any(|p| p < self.wall_px || p >= self.side_px - self.wall_px);
        if !shell && y >= self.wall_px + self.fill_rows {
            return None;
        }
        Some((self.mesh.map([f(x), f(y)]), if shell { mats.shell } else { self.fill }))
    }
}

impl Gelatin {
    fn free_slot(&self) -> Option<u8> {
        (0..LIMIT as u8).find(|&slot| self.cubes.iter().all(|cube| cube.slot != slot))
    }

    pub(crate) fn update_look(&self, live: &mut jp_gpu::Live, table: &jp_materials::Table, pixel_m: f32, density: f32) {
        let mut look = [GelatinLook::default(); LIMIT];
        for cube in self.cubes.iter().filter(|c| c.tear.is_none()) {
            let (Some(flow), Some(row)) = (cube.flow, table.get(MaterialId(cube.fill))) else { continue };
            let [x, y, width, slope, bow] = [flow.x_px, flow.top_px, flow.half_width_px, flow.slope, flow.bow_px];
            let [r, g, b] = row.colour_rgb.map(|c| f32::from(c) / 255.);
            let [dr, dg, db] = row.deep_rgb.unwrap_or(row.colour_rgb).map(|c| f32::from(c) / 255.);
            let path = (0.045 + 0.047 * cube.side_px as f32 * pixel_m).min(0.11);
            let hot = ((row.temperature_c - 120.) / 600.).clamp(0., 0.97);
            let streak = row.viscosity_pa_s / (row.viscosity_pa_s + 0.5);
            look[cube.slot as usize] = GelatinLook {
                flow: [x, y, width, slope],
                wave: [bow, path, density.max(1.), streak],
                near: [r, g, b, row.absorption_per_m],
                deep: [dr, dg, db, hot],
            };
        }
        live.set_gelatin_look(look);
    }
}

#[wasm_bindgen]
impl GpuView {
    /// Current solver liquids, by stable material table id.
    pub fn gelatin_liquids(&self) -> Vec<u16> {
        if !self.entities_supported() {
            return Vec::new();
        }
        (1..=self.sim.table.len() as u16)
            .filter(|id| self.sim.table.family(MaterialId(*id)) == Some(Family::Liquid) && self.live.particle_kg(*id).is_some())
            .collect()
    }

    /// Place a sealed, liquid-filled square in open space, world pixels with y up.
    pub fn spawn_gelatin(&mut self, x: f32, y: f32, fill: u16) -> Option<u32> {
        self.spawn_gelatin_sized(x, y, fill, 0)
    }

    /// As `spawn_gelatin`, with a small, medium or large square (size 0, 1 or 2).
    pub fn spawn_gelatin_sized(&mut self, x: f32, y: f32, fill: u16, size: u8) -> Option<u32> {
        let play_side = *SIDES_PLAY_PX.get(usize::from(size))?;
        if !self.entities_supported() || !(x.is_finite() && y.is_finite()) {
            return None;
        }
        let s = self.sim.settings.pixel_size_m;
        let density = jp_scene::scenes::sandbox_density_at(s, self.sim.settings.play_pixel_m).clamp(1, MAX_DENSITY);
        let side = play_side * density;
        let half = side / 2;
        let (cx, cy) = (x.round() as i32, y.round() as i32);
        if !(half..self.sensed.w - half).contains(&cx) || !(half..self.sensed.h - half).contains(&cy) {
            return None;
        }
        let world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
        for py in cy - half..cy + half {
            for px in cx - half..cx + half {
                let [wx, wy] = [px, py].map(|p| (p as f32 + 0.5) * s);
                if world.at(px, py).kind.solid() || world.sim.bodies.iter().any(|(b, p)| world.sim.bodies.mask_visible(b.id) && covers(&p, &b.mask, s, wx, wy))
                {
                    return None;
                }
            }
        }
        let slot = self.gelatin.free_slot()?;
        let ratio = play_side as f32 / SIDES_PLAY_PX[0] as f32;
        let mut cube = Cube::new(Membrane::square([cx as f32, cy as f32], half as f32, ratio), side, WALL_PLAY_PX * density, fill, slot);
        let mats = cube.materials(&world.sim.table, world.live, s)?;
        if !world.live.can_place_particles(cube.parcels() as usize) || !cube.register(world.sim, mats) {
            return None;
        }
        let id = cube.ids[0];
        self.gelatin.cubes.push(cube);
        self.bodies.tick_with_forces(&mut self.sim, &mut self.live, 0., Vec::new());
        Some(id)
    }

    /// The backdrop lens takes the same rounded outline as the matter stamp, in world pixels.
    /// The first value is the number of points per cube, followed by the packed outlines.
    pub fn gelatin_outlines(&self) -> Vec<f32> {
        let mut cubes = self.gelatin.cubes.iter().filter(|c| c.tear.is_none()).peekable();
        if cubes.peek().is_none() {
            return Vec::new();
        }
        let mut out = vec![OUTLINE_POINTS as f32];
        out.extend(cubes.flat_map(|c| contour(&c.last_raster).into_iter().flat_map(|p| p.at)));
        out
    }

    /// Per intact cube: chamber centre x, top y, half-width, internal flow tilt and bow, fill fraction, and whether fixed terrain pins it.
    pub fn gelatin_fluid_state(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for c in self.gelatin.cubes.iter().filter(|c| c.tear.is_none()) {
            if let Some(s) = c.flow {
                out.extend([s.x_px, s.top_px, s.half_width_px, s.slope, s.bow_px, c.fraction(), u8::from(c.buried) as f32]);
            }
        }
        out
    }

    /// Probe: a row per intact cube (centre, area and rest area, strain, fill and outline), then burst counters.
    pub fn gelatin_state(&self) -> Vec<f32> {
        let mut out = vec![self.gelatin.bursts as f32, self.gelatin.released as f32];
        for cube in self.gelatin.cubes.iter().filter(|c| c.tear.is_none()) {
            let [x, y] = cube.mesh.centre();
            out.extend([x, y, cube.mesh.area(), cube.cells() as f32, cube.mesh.strain, f32::from(cube.fill)]);
            out.extend(cube.mesh.points.into_iter().flatten());
        }
        out
    }
}

impl GpuView {
    pub(crate) fn clear_gelatin(&mut self) {
        for c in &mut self.gelatin.cubes {
            c.remove_masks(&mut self.sim);
        }
        self.gelatin = Gelatin::default();
    }

    pub(crate) fn erase_gelatin(&mut self, rect: PixelRect) -> Vec<u32> {
        let before = self.gelatin.cubes.len();
        self.gelatin.cubes.retain_mut(|c| {
            if c.tear.is_some() || c.buried || (c.ground_revision != Some(self.sim.world.revision()) && c.fixed_cover(&self.sim.world, &self.sim.table)) {
                return true;
            }
            let outline = contour(&c.last_raster);
            let cut = raster::bounds(outline.iter().map(|p| p.at));
            let touched = (rect.y0.max(cut[1])..rect.y1.min(cut[3]))
                .any(|y| (rect.x0.max(cut[0])..rect.x1.min(cut[2])).any(|x| raster::contains([x as f32 + 0.5, y as f32 + 0.5], &outline)));
            if !touched {
                return true;
            }
            c.remove_masks(&mut self.sim);
            false
        });
        if self.gelatin.cubes.len() != before {
            self.bodies.tick_with_forces(&mut self.sim, &mut self.live, 0., Vec::new());
        }
        self.gelatin.cubes.iter().flat_map(|c| c.ids).filter(|&id| id != 0).collect()
    }

    pub(crate) fn step_gelatin(&mut self, input: &Input, forces: &[BodyForces]) {
        let s = self.sim.settings.pixel_size_m;
        let mut regions = [[0.; 4]; GELATIN_SLOTS];
        for c in &self.gelatin.cubes {
            if c.wet > 0.6 && c.tear.is_none() && !c.buried {
                let [x, y] = c.mesh.centre();
                regions[c.slot as usize] = [x, y, (4. * c.side_px as f32).powi(2), length(average(&c.mesh.velocity)) * s];
            }
        }
        let mut changes = 0u32;
        if self.gelatin.cubes.is_empty() {
            self.live.set_chamber_regions(regions, changes);
            return;
        }
        let gravity_m_s2 = self.sim.settings.gravity_m_s2;
        let gravity = gravity_m_s2 / s;
        let dt = self.tick_s;
        let scale = jp_play::world_scale_of(self.sim.settings.play_pixel_m);
        let max_speed = (SPEED_M_S * scale.sqrt() / s).min(5. / dt);
        let brush = input.push.then(|| {
            let (x, y) = self.live.to_world_px(input.x, input.y);
            ([x, y], self.live.push_radius_m() / s)
        });
        let (bursts, released) = (&mut self.gelatin.bursts, &mut self.gelatin.released);
        let mut spill_room = SPILL_PER_TICK;
        self.gelatin.cubes.retain_mut(|cube| {
            let Some(mats) = cube.materials(&self.sim.table, &self.live, s) else {
                cube.remove_masks(&mut self.sim);
                return false;
            };
            let mut world = World { sim: &mut self.sim, live: &mut self.live, sensed: &mut self.sensed };
            if cube.tear.is_none() {
                let revision = world.sim.world.revision();
                if cube.ground_revision != Some(revision) {
                    cube.buried = cube.fixed_cover(&world.sim.world, &world.sim.table);
                    cube.ground_revision = Some(revision);
                }
                if cube.buried {
                    for id in cube.ids {
                        world.sim.bodies.take_puppet(id);
                    }
                    cube.mesh.velocity = [[0.; 2]; NODES];
                    cube.pressure = [[0.; 2]; NODES];
                    cube.wet = 0.;
                    cube.publish_motion(world.sim, mats);
                    return true;
                }
                let velocity_before = average(&cube.mesh.velocity);
                let mut dv = [[0.; 2]; NODES];
                let mut push = [[0.; 2]; NODES];
                let mut wet_faces = [0.0f32; SIDES];
                for (side, id) in cube.ids.into_iter().enumerate() {
                    let hit = world.sim.bodies.take_puppet(id).unwrap_or([0.; 2]);
                    let factor = NODES as f32 / (mats.kg * s);
                    Membrane::side_kick(&mut push, side, bounded(mul(hit, factor), max_speed));
                    let mut ns = [0.; 2];
                    let mut torque = 0.;
                    for (_, rows) in forces {
                        if let Some((_, f)) = rows.iter().find(|(k, _)| *k == id)
                            && f[..3].iter().all(|v| v.is_finite())
                        {
                            ns = add(ns, mul([f[0], f[1]], dt));
                            torque += f[2] * dt;
                            wet_faces[side] += f[3];
                        }
                    }
                    let change = mul(ns, factor);
                    Membrane::side_kick(&mut dv, side, bounded(change, max_speed));
                    let a = side * 2;
                    let b = (a + 2) % NODES;
                    let edge = sub(cube.mesh.points[b], cube.mesh.points[a]);
                    let couple = mul(unit([-edge[1], edge[0]]), torque * NODES as f32 / (mats.kg * s * s * length(edge).max(1.)));
                    dv[a] = sub(dv[a], bounded(couple, max_speed));
                    dv[b] = add(dv[b], bounded(couple, max_speed));
                }
                if let Some((p, r)) = brush {
                    for (dv, point) in push.iter_mut().zip(cube.mesh.points) {
                        let away = sub(point, p);
                        let falloff = (1. - length(away) / r.max(1.)).max(0.);
                        *dv = add(*dv, mul(unit(away), falloff * BRUSH_ACCEL_M_S2 * dt / s));
                    }
                }
                let reaction = RefCell::new(Vec::new());
                let cells = RefCell::new(std::collections::HashMap::new());
                // A sweep samples hundreds of pixels before applying any reaction. Resolve each rigid
                // pose once here and refresh for the next chamber after the impulses and mask edits.
                let others: Vec<_> = world.sim.bodies.iter().filter(|(b, _)| !cube.ids.contains(&b.id)).collect();
                let wall = |p: Point| {
                    let [x, y] = p.map(|f| f.floor() as i32);
                    *cells.borrow_mut().entry((x, y)).or_insert_with(|| solid_at(&world, p, others.iter().copied()))
                };
                // Pressure comes back one or more ticks late. A wet chamber
                // accelerates the fluid around it too. Apply the same added
                // inertia to weight and load to preserve static balance.
                let span = cube.side_px as f32 * forces.len().max(1) as f32;
                let contact = wet_faces.iter().sum::<f32>() / span;
                if !forces.is_empty() {
                    let opposing = wet_faces[0].min(wet_faces[2]) + wet_faces[1].min(wet_faces[3]);
                    // A shallow bank can wet the lower corners without
                    // entraining the bulk of a pool. Keep its crossing open.
                    let immersed = cube.wet > 0.6 && raster::filled_passages(&cube.mesh, world.sensed);
                    let target = if immersed || contact > 2.5 || wet_faces.iter().all(|&n| n > 0.03 * span) {
                        1.
                    } else if opposing > 0.03 * span || contact > 0.48 {
                        0.5
                    } else {
                        0.
                    };
                    cube.wet += (target - cube.wet).clamp(-2. * dt, 0.65 * dt);
                }
                let wet = cube.wet.powi(3);
                let displaced = 1000. * s.powi(3) * cube.cells() as f32 * wet;
                let response = mats.kg / (mats.kg + displaced);
                // Implicit drag acts on this tick's incoming load too.
                // Weight and pressure share the same centre-of-mass factor.
                let pooled = wet * wet;
                let drag = 1. / (1. + dt * (65. * wet + 535. * pooled));
                let loss = 1. / (1. + dt * (78. * wet + 720. * pooled));
                // Spread each pressure reply over the entrained water's
                // response time. Retain the remainder. Direct hits bypass it.
                let share = dt / (dt + PRESSURE_RESPONSE_S * wet);
                for (change, pending) in dv.iter_mut().zip(&mut cube.pressure) {
                    let total = add(*pending, *change);
                    *change = mul(total, share);
                    *pending = sub(total, *change);
                }
                let mean = average(&dv);
                let translation = add(mul(mean, response * drag), mul(velocity_before, drag - 1.));
                let dv = std::array::from_fn(|i| {
                    let relative = sub(cube.mesh.velocity[i], velocity_before);
                    let flex = add(mul(sub(dv[i], mean), response * loss), mul(relative, loss - 1.));
                    bounded(add(push[i], add(translation, flex)), 0.65 * max_speed)
                });
                cube.tear = cube.mesh.step(dt, gravity * response * drag, max_speed, dv, wall, |c| reaction.borrow_mut().push(c));
                for c in reaction.into_inner() {
                    let inward = dot(c.incoming_px_s, c.normal).min(0.);
                    let impulse = mul(c.normal, inward * s * mats.kg / NODES as f32);
                    let taken = world.sim.bodies.impulse_at_bounded(c.body, mul(c.at, s), impulse, s, max_speed * s);
                    self.props.note_contact(c.body, taken * length(impulse) / dt);
                }
                let [x0, _, x1, y1] = raster::bounds(cube.mesh.points);
                if y1 < 0 || x1 < 0 || x0 > world.sensed.w {
                    cube.remove_masks(world.sim);
                    return false;
                }
                if cube.tear.is_some() {
                    cube.remove_masks(world.sim);
                    *bursts += 1;
                } else {
                    let acceleration = mul(sub(average(&cube.mesh.velocity), velocity_before), s / dt);
                    let centre = cube.mesh.centre();
                    let (angular, radial) = cube.mesh.points.iter().zip(cube.mesh.velocity).fold((0., 0.), |(angular, radial), (&point, v)| {
                        let r = sub(point, centre);
                        (angular + cross(r, v), radial + dot(r, r))
                    });
                    let previous = cube.slosh;
                    cube.slosh.step(dt, gravity_m_s2, cube.side_px as f32 * s, mats.viscosity_m2_s, acceleration, angular / radial.max(1.));
                    let moved = cube.publish(world.sim, mats);
                    // Keep the pressure guard through delayed loads from a changing footprint.
                    cube.mask_response_s = if moved { PRESSURE_RESPONSE_S } else { (cube.mask_response_s - dt).max(0.) };
                    if cube.mask_response_s > 0. {
                        changes |= 1 << cube.slot;
                    }
                    if moved || cube.slosh != previous {
                        cube.update_flow();
                    }
                    if moved {
                        cube.ground_revision = None;
                    }
                }
            }
            if let Some(edge) = cube.tear {
                let (made, energetic) = spill(cube, &mut world, mats, edge, max_speed * s, &mut spill_room);
                *released += made;
                if energetic {
                    self.explosives.arm_if_energetic(cube.fill);
                }
            }
            cube.next < cube.cells()
        });
        self.live.set_chamber_regions(regions, changes);
    }
}

fn solid_at<'a>(world: &World<'_>, p: Point, bodies: impl Iterator<Item = (&'a jp_bodies::Body, jp_bodies::Pose)>) -> Option<Wall> {
    let [x, y] = p.map(|v| v.floor() as i32);
    surface_among(world, x, y, bodies, false).map(|s| {
        let (body, velocity_px_s) = s.rigid.map_or((0, [0.; 2]), |r| {
            let arm = sub(p, r.centre_px);
            let linear = mul(r.velocity_m_s, 1. / world.sim.settings.pixel_size_m);
            (r.id, add(linear, mul([-arm[1], arm[0]], r.spin_rad_s)))
        });
        Wall { compliant: body != 0 && world.sim.bodies.gelatin_slot(body).is_some(), body, grip: s.grip, restitution: s.bounce, velocity_px_s }
    })
}

fn spill(c: &mut Cube, world: &mut World<'_>, mats: Materials, edge: usize, max_m_s: f32, room: &mut u32) -> (u32, bool) {
    let centre = c.mesh.centre();
    let opening = mix(c.mesh.points[edge], c.mesh.points[(edge + 1) % NODES], 0.5);
    let outward = unit(sub(opening, centre));
    let drift = mul(average(&c.mesh.velocity), mats.pixel_m);
    let surge = ((c.mesh.strain - 0.18).max(0.) * max_m_s).min(max_m_s * 0.45);
    let mut used = BTreeSet::new();
    let mut emitted_fill = false;
    let mut placed = 0;
    let bounds = (world.sensed.w as f32, world.sensed.h as f32);
    while c.next < c.cells() && *room > 0 && world.live.can_place_particles(1) {
        let Some((target, material)) = c.parcel(mats) else {
            c.next += 1;
            *room -= 1;
            continue;
        };
        if target[0] < 0. || target[0] >= bounds.0 || target[1] < 0. {
            c.next += 1;
            *room -= 1;
            continue;
        }
        let mut open = |p: Point| {
            let [x, y] = p.map(|v| v.floor() as i32);
            if x < 0 || y < 0 || x >= bounds.0 as i32 || y >= bounds.1 as i32 || used.contains(&(x, y)) || solid_at(world, p, world.sim.bodies.iter()).is_some()
            {
                return false;
            }
            used.insert((x, y));
            true
        };
        let [vx, vy] = bounded(add(drift, mul(outward, surge * (1. - length(sub(target, opening)) / (2. * c.mesh.half_px)).max(0.))), max_m_s);
        let p = if open(target) {
            Some(target)
        } else {
            let tangent = [-outward[1], outward[0]];
            (1..=12)
                .find_map(|distance| [-2., 0., 2.].into_iter().map(|t| add(add(opening, mul(outward, distance as f32)), mul(tangent, t))).find(|&p| open(p)))
        };
        let Some([x, y]) = p else { break };
        if !world.live.place_moving(x, y, vx, vy, material) {
            break;
        }
        emitted_fill |= material == c.fill;
        placed += 1;
        c.next += 1;
        *room -= 1;
    }
    (placed, emitted_fill)
}
