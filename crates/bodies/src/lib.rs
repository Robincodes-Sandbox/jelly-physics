//! Rigid bodies of pixels (brief 5.5, ADR 0017). A body is a pixel mask and a pose. The mask is the truth for mass
//! and drawing; rectangles fitted to it are only for contact. Static ground is the anchored world pixels, as
//! rectangles. The contact solver is rapier2d, built with its cross-platform determinism feature.

mod damage;
#[cfg(test)]
mod driven_tests;
mod drawn;
mod edit;
mod footprint;
mod gauge;
mod hit;
mod late;
mod loose;
#[cfg(test)]
mod loose_tests;
mod machine;
mod machine_build;
mod machine_drive;
#[cfg(test)]
mod machine_tests;
mod machine_tilt;
mod machine_tyre;
mod mask;
mod parting;
mod pins;
pub use pins::{JointMode, Pin};
mod puppet;
#[cfg(test)]
mod rolling_tests;
mod seams;
mod turret;
mod vehicle;

pub use damage::Damage;
pub use drawn::{largest_piece, mask_centre};
pub use edit::{BODIES_MAX, BodyEdit, EDIT_CELLS_MAX, Edit, KG_PER_UNIT, Piece, SPLIT_PIECES_MAX};
pub use gauge::Contacts;
pub use hit::Hit;
pub use loose::LAYER_PX;
pub use machine::{ArmSpec, DriveSpec, Form, JointKind, JointSpec, MachineSpec, PartSpec, Servo, Shape};
pub use machine_drive::{Intent, MachineState};
pub use mask::{Mask, MassProps, Rect, rects};
pub use puppet::PuppetMatter;
pub use turret::{TURRET, TurretSpec};
pub use vehicle::{Lay, MBT, Reaction, TankSpec, Vehicle, elevation_to};

use jp_base::dmath::{DEG, tan};
use jp_base::hash::StateHasher;
use jp_materials::{MaterialId, Settings, Table};
use jp_world::{ChunkKey, FLAG_ANCHORED, World};
use rapier2d::prelude::*;
use std::collections::{BTreeMap, HashMap};

/// One body: the mask, what follows from it, and the solver's handle.
#[derive(Clone, Debug)]
pub struct Body {
    pub id: u32,
    pub mask: Mask,
    pub mass: MassProps,
    /// How many times its mask has been edited under this id (`Bodies::edit`, `Bodies::damage`): what draws it from
    /// a cache keyed by id rebuilds when this changes.
    pub edits: u32,
    handle: RigidBodyHandle,
    /// A driven body follows this and nothing pushes it (pixel-game-4#252).
    path: Option<Path>,
}

impl Body {
    /// Whether the body is kinematic: it follows its path, and forces, contacts and the matter's push do not move it.
    pub fn driven(&self) -> bool {
        self.path.is_some()
    }
}

/// A sine stroke for a driven body: its frame's origin at `origin_m + stroke_m sin(2 pi t / period_s)`, t counted in
/// rigid steps since the body was added, so the path is the same every run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub origin_m: [f32; 2],
    pub stroke_m: [f32; 2],
    pub period_s: f32,
    steps: u32,
}

impl Path {
    pub fn new(origin_m: [f32; 2], stroke_m: [f32; 2], period_s: f32) -> Path {
        Path { origin_m, stroke_m, period_s, steps: 0 }
    }

    /// Where the origin is after `steps` steps of `dt` seconds.
    pub fn at(&self, steps: u32, dt: f32) -> [f32; 2] {
        let k = (std::f64::consts::TAU * f64::from(steps) * f64::from(dt) / f64::from(self.period_s)).sin() as f32;
        [self.origin_m[0] + self.stroke_m[0] * k, self.origin_m[1] + self.stroke_m[1] * k]
    }
}

/// Where a body is: its frame's origin in metres, the frame's rotation as cosine and sine, and its motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x_m: f32,
    pub y_m: f32,
    pub cos: f32,
    pub sin: f32,
    pub vx_m_s: f32,
    pub vy_m_s: f32,
    pub spin_rad_s: f32,
    pub sleeping: bool,
}

/// How a new body starts moving.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Launch {
    pub vx_m_s: f32,
    pub vy_m_s: f32,
    pub spin_rad_s: f32,
}

pub struct Bodies {
    world: PhysicsWorld,
    bodies: Vec<Body>,
    next_id: u32,
    /// The ground's colliders by chunk, with the chunk revision they were built from.
    ground: BTreeMap<ChunkKey, (u64, Vec<ColliderHandle>)>,
    /// The world revision the ground colliders were built from.
    ground_revision: Option<u64>,
    /// The collider count and ground revision the CCD solver's fixed-target list was last cleared at.
    ccd_seen: (usize, Option<u64>),
    /// Bodies given a force this tick, cleared after the step. Only these are touched mutably: rapier counts every
    /// body taken mutably as modified and revisits it in the next step, which made 2,000 sleeping bodies cost.
    forced: Vec<RigidBodyHandle>,
    /// Each body's place in `bodies`, so the per-tick work walks the solver's awake set, not every body.
    index: HashMap<RigidBodyHandle, usize>,
    /// Bodies added since the last step: the solver's awake set takes them in only during the step.
    fresh: Vec<RigidBodyHandle>,
    /// Driven machines (vehicle.rs): each one's parts, its track colliders' belts, and loose-ground traction to push.
    vehicles: Vec<vehicle::Vehicle>,
    belts: HashMap<ColliderHandle, vehicle::Belt>,
    /// Grip on loose ground to push before the next step (loose.rs): part id, force N, torque N m.
    pending: Vec<(u32, [f32; 2], f32)>,
    /// Machines (machine.rs, pixel-game-4#272): each one's wheels, welds and intent, and the hosts laid to an angle.
    machines: Vec<machine_drive::Machine>,
    lay_to: HashMap<u32, f32>,
    /// The machines' wheel colliders and their rolling radii, m (machine_tyre.rs).
    tyres: HashMap<ColliderHandle, f32>,
    /// Bodies a character poses (puppet.rs).
    puppets: BTreeMap<u32, puppet::Puppet>,
    pins: BTreeMap<u32, pins::Binding>,
}

impl Default for Bodies {
    fn default() -> Self {
        Bodies {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
            next_id: 0,
            ground: BTreeMap::new(),
            ground_revision: None,
            ccd_seen: (0, None),
            forced: Vec::new(),
            index: HashMap::new(),
            fresh: Vec::new(),
            vehicles: Vec::new(),
            belts: HashMap::new(),
            pending: Vec::new(),
            machines: Vec::new(),
            lay_to: HashMap::new(),
            tyres: HashMap::new(),
            puppets: BTreeMap::new(),
            pins: BTreeMap::new(),
        }
    }
}

fn friction(table: &Table, id: u16) -> (f32, f32) {
    table.get(MaterialId(id)).map_or((0.0, 0.0), |m| (tan(m.friction_angle_deg * DEG), m.restitution))
}

/// The materials present among `ids`, ascending, so colliders are built in a fixed order.
fn materials_in(ids: &[u16]) -> Vec<u16> {
    let mut seen: Vec<u16> = ids.iter().copied().filter(|m| *m != 0).collect();
    seen.sort_unstable();
    seen.dedup();
    seen
}

/// The rectangles covering the cells of a w by h frame where `inside` holds, as a compound's parts, metres.
pub(crate) fn cuboids(s: f32, w: i32, h: i32, inside: impl Fn(i32, i32) -> bool) -> Vec<(rapier2d::math::Pose, SharedShape)> {
    rects(0, 0, w, h, inside)
        .into_iter()
        .map(|r| {
            let (hx, hy) = ((r.x1 - r.x0) as f32 * s / 2.0, (r.y1 - r.y0) as f32 * s / 2.0);
            let centre = Vector::new(r.x0 as f32 * s + hx, r.y0 as f32 * s + hy);
            (rapier2d::math::Pose::from_translation(centre), SharedShape::cuboid(hx, hy))
        })
        .collect()
}

/// One compound collider per material: each keeps its own friction and restitution.
fn colliders(table: &Table, s: f32, w: i32, h: i32, cells: &[u16]) -> Vec<Collider> {
    let mut out = Vec::new();
    for m in materials_in(cells) {
        let shapes = cuboids(s, w, h, |x, y| cells[(y * w + x) as usize] == m);
        let (mu, e) = friction(table, m);
        out.push(ColliderBuilder::compound(shapes).density(0.0).friction(mu).restitution(e).build());
    }
    out
}

impl Bodies {
    /// Adds a body with its frame's origin at (x_m, y_m), unrotated. A mask with no matter adds nothing.
    pub fn add(&mut self, table: &Table, settings: &Settings, mask: Mask, x_m: f32, y_m: f32, launch: Launch) -> Option<u32> {
        let pose = Pose { x_m, y_m, cos: 1.0, sin: 0.0, vx_m_s: launch.vx_m_s, vy_m_s: launch.vy_m_s, spin_rad_s: launch.spin_rad_s, sleeping: false };
        let id = self.next_id;
        self.insert(table, settings, mask, pose, id, None)?;
        self.next_id += 1;
        Some(id)
    }

    /// Adds a driven body (kinematic, rapier's position-based kind) that follows `path` from the first step: nothing
    /// moves it, and it moves the matter as an infinitely heavy body does. Its frame's origin starts at the path's.
    pub fn add_driven(&mut self, table: &Table, settings: &Settings, mask: Mask, path: Path) -> Option<u32> {
        let pose = Pose { x_m: path.origin_m[0], y_m: path.origin_m[1], cos: 1.0, sin: 0.0, vx_m_s: 0.0, vy_m_s: 0.0, spin_rad_s: 0.0, sleeping: false };
        let id = self.next_id;
        self.insert(table, settings, mask, pose, id, Some(path))?;
        self.next_id += 1;
        Some(id)
    }

    /// Puts back a saved body under its own id, rotated and moving as saved (ADR 0031). The contact solver's caches
    /// start empty, so a restored pile matches the saved one in pose, not bit for bit in the steps after.
    pub fn restore(&mut self, table: &Table, settings: &Settings, id: u32, mask: Mask, pose: Pose) -> Option<()> {
        self.insert(table, settings, mask, pose, id, None)?;
        self.next_id = self.next_id.max(id + 1);
        Some(())
    }

    /// Sets the id the next body will take, so ids after a load continue the saved run's.
    pub fn set_next_id(&mut self, id: u32) {
        self.next_id = self.next_id.max(id);
    }

    fn insert(&mut self, table: &Table, settings: &Settings, mask: Mask, p: Pose, id: u32, path: Option<Path>) -> Option<()> {
        let s = settings.pixel_size_m;
        let mass = mask.mass(table, f64::from(s));
        if mass.mass_kg <= 0.0 {
            return None;
        }
        let props = MassProperties::new(Vector::new(mass.com_m[0] as f32, mass.com_m[1] as f32), mass.mass_kg as f32, mass.inertia_kg_m2 as f32);
        let rb = if path.is_some() {
            RigidBodyBuilder::kinematic_position_based().translation(Vector::new(p.x_m, p.y_m)).can_sleep(false)
        } else {
            RigidBodyBuilder::dynamic()
                .translation(Vector::new(p.x_m, p.y_m))
                .linvel(Vector::new(p.vx_m_s, p.vy_m_s))
                .angvel(p.spin_rad_s)
                .sleeping(p.sleeping)
                .additional_mass_properties(props)
        };
        // Contacts are looked for once a tick, a fraction of a pixel ahead; a body at 6 m/s moves 7 px in one.
        let handle = self.world.insert_body(rb.soft_ccd_prediction(settings.bodies.contact_ahead_px * s));
        if (p.cos, p.sin) != (1.0, 0.0)
            && let Some(rb) = self.world.bodies.get_mut(handle)
        {
            rb.set_rotation(Rotation::from_cos_sin_unchecked(p.cos, p.sin), false);
        }
        for c in colliders(table, s, mask.w, mask.h, &mask.material) {
            self.world.insert_collider(c, Some(handle));
        }
        // Its mass now: rapier's inverse mass is 0 until the next step, so an impulse on a body just made is lost (#295).
        if let Some(rb) = self.world.bodies.get_mut(handle) {
            rb.recompute_mass_properties_from_colliders(&self.world.colliders);
        }
        self.index.insert(handle, self.bodies.len());
        if !p.sleeping {
            self.fresh.push(handle);
        }
        self.bodies.push(Body { id, mask, mass, edits: 0, handle, path });
        Some(())
    }

    /// The id the next body will take.
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Body, Pose)> {
        self.bodies.iter().filter_map(|b| self.world.bodies.get(b.handle).map(|rb| (b, pose(rb))))
    }

    pub fn get(&self, id: u32) -> Option<(&Body, Pose)> {
        let b = self.bodies.iter().find(|b| b.id == id)?;
        self.world.bodies.get(b.handle).map(|rb| (b, pose(rb)))
    }

    /// The largest contact impulse summed over a single collider pair, N s, after the rigid step.
    pub fn peak_contact_impulse_ns(&self, id: u32) -> f32 {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return 0.0 };
        let Some(rb) = self.world.bodies.get(b.handle) else { return 0.0 };
        rb.colliders()
            .iter()
            .flat_map(|&collider| self.world.narrow_phase.contact_pairs_with(collider))
            .map(|pair| pair.total_impulse_magnitude())
            .fold(0.0, f32::max)
    }

    /// Where a point fixed in a body's frame is in the world, metres, and how fast it moves, m/s.
    pub fn point_motion(&self, id: u32, local_m: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        let (b, p) = self.get(id)?;
        let at = |x: f32, y: f32| [p.x_m + x * p.cos - y * p.sin, p.y_m + x * p.sin + y * p.cos];
        let point = at(local_m[0], local_m[1]);
        let com = at(b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
        let (rx, ry) = (point[0] - com[0], point[1] - com[1]);
        Some((point, [p.vx_m_s - p.spin_rad_s * ry, p.vy_m_s + p.spin_rad_s * rx]))
    }

    /// Removes each exposed body whose centre of mass lies in x0..x1 by y0..y1, metres.
    pub fn remove_in(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.remove_in_except(x0, y0, x1, y1, &[]);
    }

    pub fn remove_in_except(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, keep: &[u32]) {
        let world = &mut self.world;
        self.bodies.retain(|b| {
            if keep.contains(&b.id) || self.puppets.get(&b.id).is_some_and(|p| !p.visible) {
                return true;
            }
            let inside = world.bodies.get(b.handle).is_some_and(|rb| {
                // A puppet's collider-free frame is at the mask origin. Its mass is in the stamp.
                let c = if self.puppets.contains_key(&b.id) {
                    rb.position() * Vector::new(b.mass.com_m[0] as f32, b.mass.com_m[1] as f32)
                } else {
                    rb.center_of_mass()
                };
                c.x >= x0 && c.x < x1 && c.y >= y0 && c.y < y1
            });
            if inside {
                world.remove_body(b.handle);
            }
            !inside
        });
        self.reindex();
    }

    /// Removes one body by id, leaving other bodies at the same position alone.
    pub fn remove(&mut self, id: u32) {
        self.puppets.remove(&id);
        if let Some(i) = self.bodies.iter().position(|body| body.id == id) {
            let body = self.bodies.remove(i);
            self.world.remove_body(body.handle);
            self.reindex();
        }
    }

    fn reindex(&mut self) {
        self.prune_pins();
        self.index = self.bodies.iter().enumerate().map(|(i, b)| (b.handle, i)).collect();
    }

    /// The awake bodies and those added since the last step, ascending.
    fn awake(&self) -> Vec<usize> {
        let handles = self.world.islands.active_bodies().chain(self.fresh.iter().copied());
        let mut out: Vec<usize> = handles.filter_map(|h| self.index.get(&h).copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The body whose mask covers the point, and the point in that body's frame, metres. `s` is the pixel size.
    pub fn body_at(&self, x_m: f32, y_m: f32, s: f32) -> Option<(u32, [f32; 2])> {
        self.iter().filter(|(b, _)| self.mask_visible(b.id)).find_map(|(b, p)| {
            let (dx, dy) = (x_m - p.x_m, y_m - p.y_m);
            let local = [dx * p.cos + dy * p.sin, -dx * p.sin + dy * p.cos];
            let (u, v) = ((local[0] / s).floor() as i32, (local[1] / s).floor() as i32);
            (b.mask.at(u, v) != 0).then_some((b.id, local))
        })
    }

    /// A force for the coming step at a point fixed in the body's frame; the force keeps its direction in the world.
    /// The moment is taken about the centre of mass from the mask, which a body added this tick already has.
    pub fn add_force(&mut self, id: u32, local_m: [f32; 2], force_n: [f32; 2]) {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return };
        let Some(rb) = self.world.bodies.get_mut(b.handle) else { return };
        let (r, f) = (Vector::new(local_m[0] - b.mass.com_m[0] as f32, local_m[1] - b.mass.com_m[1] as f32), Vector::new(force_n[0], force_n[1]));
        let (c, sn) = (rb.rotation().cos(), rb.rotation().sin());
        let arm = Vector::new(c * r.x - sn * r.y, sn * r.x + c * r.y);
        rb.add_force(f, true);
        rb.add_torque(arm.x * f.y - arm.y * f.x, true);
        self.forced.push(b.handle);
    }

    /// A force through the centre of mass and a torque about it, for the coming step: the matter's push summed over
    /// a body's faces (ADR 0041).
    pub fn add_wrench(&mut self, id: u32, force_n: [f32; 2], torque_n_m: f32) {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return };
        let Some(rb) = self.world.bodies.get_mut(b.handle) else { return };
        rb.add_force(Vector::new(force_n[0], force_n[1]), true);
        rb.add_torque(torque_n_m, true);
        self.forced.push(b.handle);
    }

    /// A change of velocity `dv` and of spin `dw` that should have reached the body `late_s` ago: the matter's push
    /// as the GPU path solved it with the body (ADR 0042), read back after the rigid step went on without it. It is
    /// made over the coming step of `dt_s` as a force, spread over the solver's substeps as gravity is: a push that
    /// holds a body against gravity then holds it in every substep, where a change made at the step's start lifts it
    /// by g dt (n - 1) / 2n a step against what its velocity says. The body is moved by what the change would have
    /// moved it since it was due, so a late push lands where it would have, short of the ground (late.rs); the
    /// change of velocity is made whole either way.
    pub fn kick(&mut self, id: u32, dv: [f32; 2], dw: f32, late_s: f32, dt_s: f32) {
        let Some(b) = self.bodies.iter().find(|b| b.id == id) else { return };
        if dt_s <= 0.0 {
            return;
        }
        let Some(from) = self.world.bodies.get(b.handle).filter(|rb| !rb.is_fixed()).map(|rb| *rb.position()) else { return };
        // The late move, swept against the ground (late.rs): the turn about the centre of mass, the frame's origin
        // turning with the body around it, then the shift.
        let pose = (late_s > 0.0 && !self.pins.contains_key(&id)).then(|| {
            let com = Vector::new(b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
            let r1 = Rotation::new(from.rotation.angle() + dw * late_s);
            let turned = rapier2d::math::Pose::from_parts(from.translation + from.rotation * com - r1 * com, r1);
            let skin = self.world.integration_parameters.normalized_allowed_linear_error * self.world.integration_parameters.length_unit;
            late::late_pose(&self.world, b.handle, from, turned, Vector::new(dv[0], dv[1]) * late_s, skin)
        });
        let Some(rb) = self.world.bodies.get_mut(b.handle) else { return };
        let (m, i) = (b.mass.mass_kg as f32, b.mass.inertia_kg_m2 as f32);
        rb.add_force(Vector::new(dv[0], dv[1]) * (m / dt_s), true);
        rb.add_torque(dw * i / dt_s, true);
        if let Some(p) = pose {
            rb.set_position(p, true);
        }
        self.forced.push(b.handle);
    }

    /// The anchored world pixels as fixed rectangles, one compound per material and chunk, rebuilt for a chunk when
    /// its pixels change. Cost follows the edit, not the world, and only bodies resting on the changed chunk wake.
    fn sync_ground(&mut self, world: &World, table: &Table, s: f32) {
        if self.ground_revision == Some(world.revision()) {
            return;
        }
        self.ground_revision = Some(world.revision());
        let cs = jp_world::CHUNK_SIZE;
        let gone: Vec<ChunkKey> = self.ground.keys().filter(|k| world.chunk(**k).is_none()).copied().collect();
        for k in gone {
            for h in self.ground.remove(&k).map(|g| g.1).unwrap_or_default() {
                self.world.remove_collider(h);
            }
        }
        for (k, c) in world.chunks() {
            if self.ground.get(k).is_some_and(|g| g.0 == c.revision) {
                continue;
            }
            for h in self.ground.remove(k).map(|g| g.1).unwrap_or_default() {
                self.world.remove_collider(h);
            }
            let cells: Vec<u16> = c.material.iter().zip(&c.flags).map(|(m, f)| if f & FLAG_ANCHORED != 0 { *m } else { 0 }).collect();
            let origin = Vector::new((k.x * cs) as f32 * s, (k.y * cs) as f32 * s);
            let mut handles = Vec::new();
            for mut collider in colliders(table, s, cs, cs, &cells) {
                collider.set_translation(origin);
                collider.set_active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
                handles.push(self.world.insert_collider(collider, None));
            }
            self.ground.insert(*k, (c.revision, handles));
        }
    }

    /// One tick of the rigid step. Returns the mass of the bodies that fell out of the bottom of the world (y = 0,
    /// ADR 0016), which are removed.
    pub fn step(&mut self, world: &World, table: &Table, settings: &Settings, dt: f32) -> f64 {
        if self.bodies.is_empty() {
            return 0.0;
        }
        let s = settings.pixel_size_m;
        self.sync_ground(world, table, s);
        // rapier 0.35.3 rebuilds the CCD solver's list of fixed colliders only in a step where a fast body is active, so
        // ground removed while none was leaves dead handles in it and the next shell panics indexing one. Clear it
        // whenever the colliders or the ground changed.
        let seen = (self.world.colliders.len(), self.ground_revision);
        if seen != self.ccd_seen {
            self.ccd_seen = seen;
            self.world.ccd_solver = CCDSolver::new();
        }
        let p = &mut self.world.integration_parameters;
        p.dt = dt;
        // Lengths in metres (length_unit 1), tolerances from the pixel: what the eye can see is the scale.
        let slop = settings.bodies.contact_slop_px * s;
        p.length_unit = 1.0;
        p.normalized_allowed_linear_error = slop;
        p.normalized_prediction_distance = 4.0 * slop;
        p.normalized_contact_recycle_distance = 10.0 * slop;
        p.normalized_max_linear_velocity = settings.bodies.max_speed_m_s;
        p.num_solver_iterations = settings.bodies.solver_iterations as usize;
        let spring = SpringCoefficients::new(settings.bodies.contact_hz, settings.bodies.contact_damping_ratio);
        p.contact_softness = spring;
        p.static_contact_softness = spring;
        p.max_ccd_substeps = settings.bodies.max_ccd_substeps as usize;
        self.mark_bullets(s, dt);
        self.world.gravity = Vector::new(0.0, -settings.gravity_m_s2);
        self.drive_pins(dt, s, settings.gravity_m_s2);
        self.drive_machines(dt);
        self.drive_vehicles(dt);
        for b in &mut self.bodies {
            if let Some(path) = &mut b.path {
                path.steps += 1;
                let at = path.at(path.steps, dt);
                if let Some(rb) = self.world.bodies.get_mut(b.handle) {
                    rb.set_next_kinematic_translation(Vector::new(at[0], at[1]));
                }
            }
        }
        let hooks = vehicle::Hooks { seams: seams::Seams { world, pixel_m: s }, belts: &self.belts, tyres: &self.tyres };
        self.world.step_with_events(&hooks, &());
        self.fresh.clear();
        for h in self.forced.drain(..) {
            if let Some(rb) = self.world.bodies.get_mut(h) {
                rb.reset_forces(false);
                rb.reset_torques(false);
            }
        }
        // A sleeping body has not moved, so only an awake one can have left. Removed in creation order, so the
        // outflow sums the same way every run.
        if !self.awake().into_iter().any(|i| self.below_world(&self.bodies[i])) {
            return 0.0;
        }
        let mut gone = 0.0;
        let mut keep = Vec::with_capacity(self.bodies.len());
        for b in std::mem::take(&mut self.bodies) {
            if self.below_world(&b) {
                gone += b.mass.mass_kg;
                self.world.remove_body(b.handle);
            } else {
                keep.push(b);
            }
        }
        self.bodies = keep;
        self.reindex();
        gone
    }

    fn below_world(&self, body: &Body) -> bool {
        if self.puppet_matter(body.id).is_some() {
            return false;
        }
        self.world.bodies.get(body.handle).is_none_or(|rb| {
            // A puppet has no Rapier colliders, so its rigid centre is the origin of the raster.
            let centre = if self.puppets.contains_key(&body.id) {
                rb.position() * Vector::new(body.mass.com_m[0] as f32, body.mass.com_m[1] as f32)
            } else {
                rb.center_of_mass()
            };
            centre.y < 0.0
        })
    }

    /// The solver sweeps a bullet against every other body but never one bullet against another, so a body is a
    /// bullet only on a tick it crosses more than half its own thinnest side; a thin plank at rest is a target. A
    /// bullet wakes every body its path this tick may reach: a sleeping body's resting contacts are not in the solve
    /// of the tick it wakes in, so a struck plank would fall into its supports.
    fn mark_bullets(&mut self, s: f32, dt: f32) {
        let mut paths = Vec::new();
        for i in self.awake() {
            let b = &self.bodies[i];
            let Some(rb) = self.world.bodies.get(b.handle) else { continue };
            let thin = b.mask.w.min(b.mask.h) as f32 * s;
            let v = rb.linvel();
            let fast = v.length() * dt > thin / 2.0;
            if fast {
                let (c, r) = (rb.center_of_mass(), reach(b, s));
                let end = c + v * dt;
                paths.push((c.min(end) - Vector::splat(r), c.max(end) + Vector::splat(r)));
            }
            if fast != rb.is_ccd_enabled()
                && let Some(rb) = self.world.bodies.get_mut(b.handle)
            {
                rb.enable_ccd(fast);
            }
        }
        if paths.is_empty() {
            return;
        }
        for b in &self.bodies {
            let Some(rb) = self.world.bodies.get(b.handle) else { continue };
            if !rb.is_sleeping() {
                continue;
            }
            let (c, r) = (rb.center_of_mass(), reach(b, s));
            if paths.iter().any(|(lo, hi)| c.x + r >= lo.x && c.x - r <= hi.x && c.y + r >= lo.y && c.y - r <= hi.y)
                && let Some(rb) = self.world.bodies.get_mut(b.handle)
            {
                rb.wake_up(true);
            }
        }
    }

    /// Every body's mask and motion, in a fixed order. The solver's contact caches are not hashed; their effect is.
    #[allow(clippy::should_implement_trait, reason = "feeds the project's StateHasher, not std::hash::Hasher; a std Hash impl would not fix the order")]
    pub fn hash(&self, h: &mut StateHasher) {
        for (b, p) in self.iter() {
            h.u64(u64::from(b.id));
            h.u32s(&[b.mask.w as u32, b.mask.h as u32]);
            h.u16s(&b.mask.material);
            h.u8s(&b.mask.seed);
            if let Some(units) = &b.mask.units {
                for &unit in units {
                    h.u64(unit);
                }
            }
            h.f32s(&[p.x_m, p.y_m, p.cos, p.sin, p.vx_m_s, p.vy_m_s, p.spin_rad_s]);
            h.u64(u64::from(p.sleeping));
        }
    }
}

/// The farthest a body's pixels reach from its centre of mass, as the corner of its mask frame farthest from it.
fn reach(b: &Body, s: f32) -> f32 {
    let (cx, cy) = (b.mass.com_m[0] as f32, b.mass.com_m[1] as f32);
    let (w, h) = (b.mask.w as f32 * s, b.mask.h as f32 * s);
    cx.max(w - cx).hypot(cy.max(h - cy))
}

fn pose(rb: &RigidBody) -> Pose {
    let t = rb.translation();
    let r = rb.rotation();
    let v = rb.linvel();
    Pose { x_m: t.x, y_m: t.y, cos: r.cos(), sin: r.sin(), vx_m_s: v.x, vy_m_s: v.y, spin_rad_s: rb.angvel(), sleeping: rb.is_sleeping() }
}
