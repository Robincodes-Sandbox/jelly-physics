//! Square elastic chambers coupled to the live pressure solve by four independently loaded side masks.

mod raster;
mod snapshot;

pub(crate) use snapshot::MAGIC as SNAPSHOT_MAGIC;

use crate::{GpuView, character::covers, entities::surface_skipping, strike::World};
use jp_bodies::PuppetMatter;
use jp_gpu::{BodyForces, Input};
use jp_materials::{Family, MaterialId};
use jp_play::Matter;
use jp_play::gelatin::{Membrane, NODES, OUTLINE_POINTS, Point, Wall, add, average, bounded, contour, cross, dot, length, mix, mul, sub, unit};
use jp_sim::PixelRect;
use std::{cell::RefCell, collections::BTreeSet};
use wasm_bindgen::prelude::*;

pub(crate) const BACKING: &str = "gelatin membrane";
const LIQUID: &str = "jelly";
const LIMIT: usize = 4;
const SIDES_PLAY_PX: [i32; 3] = [48, 72, 96];
const WALL_PLAY_PX: i32 = 2;
const MAX_DENSITY: i32 = 4;
const SIDES: usize = 4;
const SPILL_PER_TICK: u32 = 768;
const SPEED_M_S: f32 = 7.0;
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
    side_px: i32,
    wall_px: i32,
    // Rest-space cells are owned exactly once. After a tear, next is the first still held.
    tear: Option<usize>,
    next: u32,
    last_raster: [Point; NODES],
    ground_revision: u64,
}

#[derive(Clone, Copy)]
struct Materials {
    backing: u16,
    shell: u16,
    colour: [u8; 3],
    kg: f32,
    pixel_m: f32,
}

impl Cube {
    fn new(mesh: Membrane, side_px: i32, wall_px: i32, fill: u16) -> Self {
        Self { mesh, fill, side_px, wall_px, ids: [0; SIDES], tear: None, next: 0, last_raster: [[0.; 2]; NODES], ground_revision: 0 }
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
        let core = f64::from((self.side_px - self.wall_px * 2).pow(2));
        let kg = (core * fill_kg + (f64::from(self.cells()) - core) * shell_kg) as f32;
        Some(Materials { backing, shell, colour: row.colour_rgb, kg, pixel_m })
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
        for (side, (mask, colours, origin)) in raster::stamps(points, self.wall_px, mats, &sim.world, self.mesh.strain).into_iter().enumerate() {
            let Some(id) = sim.bodies.add_puppet(&sim.table, &sim.settings, mask, colours, origin, mats.kg * SPEED_M_S / SIDES as f32) else {
                self.remove_masks(sim);
                return false;
            };
            self.ids[side] = id;
        }
        self.last_raster = points;
        self.ground_revision = sim.world.revision();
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
            sim.bodies.set_puppet_matter(id, PuppetMatter { mass_kg, inertia_kg_m2, spin_rad_s });
        }
    }

    fn publish(&mut self, sim: &mut jp_sim::Sim, mats: Materials) {
        let points = raster::snapped(self.mesh.points);
        if points != self.last_raster || sim.world.revision() != self.ground_revision {
            for (side, (mask, colours, origin)) in raster::stamps(points, self.wall_px, mats, &sim.world, self.mesh.strain).into_iter().enumerate() {
                let id = self.ids[side];
                let v = mul(self.mesh.side_velocity(side), mats.pixel_m);
                let on = sim.bodies.pose_puppet(&sim.table, &sim.settings, id, mask, colours, origin, v);
                sim.bodies.set_puppet_visible(id, on);
            }
            self.ground_revision = sim.world.revision();
            self.last_raster = points;
        }
        self.publish_motion(sim, mats);
    }

    fn parcel(&self, mats: Materials) -> (Point, u16) {
        let side = self.side_px as u32;
        // Emit interleaved diagonal rows so the first solver tick sees both fill and torn membrane.
        let y = (self.next % side) as i32;
        let x = ((self.next / side + 7 * y as u32) % side) as i32;
        let f = |p| 2. * (p as f32 + 0.5) / self.side_px as f32 - 1.;
        let shell = [x, y].into_iter().any(|p| p < self.wall_px || p >= self.side_px - self.wall_px);
        (self.mesh.map([f(x), f(y)]), if shell { mats.shell } else { self.fill })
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
        if !self.entities_supported() || self.gelatin.cubes.len() >= LIMIT || !(x.is_finite() && y.is_finite()) {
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
        let ratio = play_side as f32 / SIDES_PLAY_PX[0] as f32;
        let mut cube = Cube::new(Membrane::square([cx as f32, cy as f32], half as f32, ratio), side, WALL_PLAY_PX * density, fill);
        let mats = cube.materials(&world.sim.table, world.live, s)?;
        if !world.live.can_place_particles(cube.cells() as usize) || !cube.register(world.sim, mats) {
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

    pub(crate) fn erase_gelatin(&mut self, rect: PixelRect) {
        let before = self.gelatin.cubes.len();
        self.gelatin.cubes.retain_mut(|c| {
            if c.tear.is_some() {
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
    }

    pub(crate) fn step_gelatin(&mut self, input: &Input, forces: &[BodyForces]) {
        if self.gelatin.cubes.is_empty() {
            return;
        }
        let s = self.sim.settings.pixel_size_m;
        let gravity = self.sim.settings.gravity_m_s2 / s;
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
                let mut dv = [[0.; 2]; NODES];
                for (side, id) in cube.ids.into_iter().enumerate() {
                    let mut ns = world.sim.bodies.take_puppet(id).unwrap_or([0.; 2]);
                    let mut torque = 0.;
                    for (_, rows) in forces {
                        if let Some((_, f)) = rows.iter().find(|(k, _)| *k == id)
                            && f[..3].iter().all(|v| v.is_finite())
                        {
                            ns = add(ns, mul([f[0], f[1]], dt));
                            torque += f[2] * dt;
                        }
                    }
                    let change = mul(ns, NODES as f32 / (mats.kg * s));
                    Membrane::side_kick(&mut dv, side, bounded(change, max_speed));
                    let a = side * 2;
                    let b = (a + 2) % NODES;
                    let edge = sub(cube.mesh.points[b], cube.mesh.points[a]);
                    let couple = mul(unit([-edge[1], edge[0]]), torque * NODES as f32 / (mats.kg * s * s * length(edge).max(1.)));
                    dv[a] = sub(dv[a], bounded(couple, max_speed));
                    dv[b] = add(dv[b], bounded(couple, max_speed));
                }
                if let Some((p, r)) = brush {
                    for (dv, point) in dv.iter_mut().zip(cube.mesh.points) {
                        let away = sub(point, p);
                        let falloff = (1. - length(away) / r.max(1.)).max(0.);
                        *dv = add(*dv, mul(unit(away), falloff * BRUSH_ACCEL_M_S2 * dt / s));
                    }
                }
                let reaction = RefCell::new(Vec::new());
                let cells = RefCell::new(std::collections::HashMap::new());
                let wall = |p: Point| {
                    let [x, y] = p.map(|f| f.floor() as i32);
                    *cells.borrow_mut().entry((x, y)).or_insert_with(|| solid_at(&world, p, &cube.ids))
                };
                cube.tear = cube.mesh.step(dt, gravity, max_speed, dv, wall, |c| reaction.borrow_mut().push(c));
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
                    cube.publish(world.sim, mats);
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
    }
}

fn solid_at(world: &World<'_>, p: Point, skip: &[u32]) -> Option<Wall> {
    let [x, y] = p.map(|v| v.floor() as i32);
    surface_skipping(world, x, y, skip).filter(|s| !s.support_only).map(|s| {
        let (body, velocity_px_s) = s.rigid.map_or((0, [0.; 2]), |r| {
            let arm = sub(p, r.centre_px);
            let linear = mul(r.velocity_m_s, 1. / world.sim.settings.pixel_size_m);
            (r.id, add(linear, mul([-arm[1], arm[0]], r.spin_rad_s)))
        });
        Wall { body, grip: s.grip, restitution: s.bounce, velocity_px_s }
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
        let (target, material) = c.parcel(mats);
        if target[0] < 0. || target[0] >= bounds.0 || target[1] < 0. {
            c.next += 1;
            *room -= 1;
            continue;
        }
        let mut open = |p: Point| {
            let [x, y] = p.map(|v| v.floor() as i32);
            if x < 0 || y < 0 || x >= bounds.0 as i32 || y >= bounds.1 as i32 || used.contains(&(x, y)) || solid_at(world, p, &[]).is_some() {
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
