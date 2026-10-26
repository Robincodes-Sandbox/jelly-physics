//! What the rig tests share: the figure as a rig on a rock floor at 3 cm, its measures (energy, centre of mass,
//! limits, joint gaps, lowest point) taken from link poses alone, so the multibody and the impulse-joint variant are
//! judged by one ruler.
#![allow(dead_code, reason = "each test file uses part of the kit")]

use jp_bodies::{Bodies, RigId, RigSpec};
use jp_character::Character;
use jp_character::rig::{rig_angles, rig_spec};
use jp_character::skeleton::Skeleton;
use jp_materials::{Settings, Table};
use jp_world::{FLAG_ANCHORED, Pixel, World};

pub const P: f32 = 0.03;
pub const DT: f32 = 1.0 / 60.0;
pub const FLOOR_PX: i32 = 4;
pub const FLOOR_M: f32 = FLOOR_PX as f32 * P;
/// Rock's tan(33 deg) and restitution, as `data/materials.toml` has them.
pub const ROCK_MU: f32 = 0.6494;
pub const ROCK_E: f32 = 0.3;

pub struct Fig {
    pub ch: Character,
    pub sk: Skeleton,
    pub spec: RigSpec,
    pub settings: Settings,
    pub table: Table,
}

impl Fig {
    pub fn new() -> Fig {
        let ch = Character::builtin().unwrap();
        let spec = rig_spec(&ch.skeleton, &ch.rig).unwrap();
        let mut settings = Settings::builtin().unwrap();
        settings.pixel_size_m = P;
        Fig { sk: ch.skeleton.clone(), ch, spec, settings, table: Table::builtin().unwrap() }
    }

    pub fn mass(&self) -> f32 {
        self.spec.links.iter().map(|l| l.mass_kg).sum()
    }
}

/// A link as the measures need it: frame origin and rotation, centre-of-mass velocity and spin.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub origin: [f32; 2],
    pub angle: f32,
    pub vel: [f32; 2],
    pub spin: f32,
}

pub fn turn(o: [f32; 2], a: f32, p: [f32; 2]) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [o[0] + c * p[0] - s * p[1], o[1] + s * p[0] + c * p[1]]
}

/// The link frames (x, y, angle) for a root pose and joint angles, by the spec alone.
pub fn frames(spec: &RigSpec, root: [f32; 3], angles: &[f32]) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = Vec::new();
    for (i, l) in spec.links.iter().enumerate() {
        out.push(match l.parent {
            None => root,
            Some(p) => {
                let pa = out[p];
                let a = pa[2] + angles.get(i).copied().unwrap_or(0.0);
                let j = turn([pa[0], pa[1]], pa[2], l.anchor_parent_m);
                let c = turn([0.0, 0.0], a, l.anchor_child_m);
                [j[0] - c[0], j[1] - c[1], a]
            }
        });
    }
    out
}

/// Kinetic plus potential energy, J.
pub fn energy(f: &Fig, links: &[Link]) -> f32 {
    let g = f.settings.gravity_m_s2;
    let mut e = 0.0;
    for (l, s) in links.iter().zip(&f.spec.links) {
        let c = turn(l.origin, l.angle, s.com_m);
        e += 0.5 * s.mass_kg * (l.vel[0] * l.vel[0] + l.vel[1] * l.vel[1]) + 0.5 * s.inertia_kg_m2 * l.spin * l.spin + s.mass_kg * g * c[1];
    }
    e
}

/// The whole body's centre of mass and its velocity.
pub fn com_motion(f: &Fig, links: &[Link]) -> ([f32; 2], [f32; 2]) {
    let (mut c, mut v, mut m) = ([0.0; 2], [0.0; 2], 0.0);
    for (l, s) in links.iter().zip(&f.spec.links) {
        let p = turn(l.origin, l.angle, s.com_m);
        for a in 0..2 {
            c[a] += s.mass_kg * p[a];
            v[a] += s.mass_kg * l.vel[a];
        }
        m += s.mass_kg;
    }
    ([c[0] / m, c[1] / m], [v[0] / m, v[1] / m])
}

pub fn wrap(a: f32) -> f32 {
    let (s, c) = a.sin_cos();
    s.atan2(c)
}

/// The largest excursion of a joint past its limits, degrees.
pub fn limit_overshoot(f: &Fig, links: &[Link]) -> f32 {
    let mut worst = 0.0f32;
    for (i, s) in f.spec.links.iter().enumerate().skip(1) {
        let q = wrap(links[i].angle - links[s.parent.unwrap()].angle);
        worst = worst.max(s.limits_rad[0] - q).max(q - s.limits_rad[1]);
    }
    worst.to_degrees()
}

/// The largest distance between a joint's centre as the parent has it and as the child has it, m.
pub fn joint_gap(f: &Fig, links: &[Link]) -> f32 {
    let mut worst = 0.0f32;
    for (i, s) in f.spec.links.iter().enumerate().skip(1) {
        let p = links[s.parent.unwrap()];
        let a = turn(p.origin, p.angle, s.anchor_parent_m);
        let b = turn(links[i].origin, links[i].angle, s.anchor_child_m);
        worst = worst.max(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt());
    }
    worst
}

/// The lowest point of any link's shape, m.
pub fn lowest(f: &Fig, links: &[Link]) -> f32 {
    let mut low = f32::INFINITY;
    for (l, s) in links.iter().zip(&f.spec.links) {
        let sh = &s.shape;
        low = low.min(turn(l.origin, l.angle, sh.a_m)[1] - sh.ra_m).min(turn(l.origin, l.angle, sh.b_m)[1] - sh.rb_m);
    }
    low
}

/// The root pose that puts the zero pose's lowest point `h` above the floor at x = 3 m.
pub fn drop_root(f: &Fig, h: f32) -> [f32; 3] {
    let low = f.sk.lowest(&f.sk.pose([0.0, 0.0], &[]));
    [3.0, FLOOR_M + h - low, 0.0]
}

pub fn stand_root(f: &Fig) -> [f32; 3] {
    drop_root(f, 0.0005)
}

/// The figure as a jp-bodies rig over a rock floor 6 m wide.
pub struct Rig {
    pub bodies: Bodies,
    pub world: World,
    pub id: RigId,
}

impl Rig {
    pub fn new(f: &Fig, root: [f32; 3], angles: &[f32]) -> Rig {
        let mut world = World::default();
        let rock = f.table.id("rock").unwrap();
        for x in 0..200 {
            for y in 0..FLOOR_PX {
                world.set_pixel(x, y, Pixel { material: rock, seed: 0, flags: FLAG_ANCHORED, ..Default::default() });
            }
        }
        let mut bodies = Bodies::default();
        let id = bodies.add_rig(&f.spec, root, angles).unwrap();
        Rig { bodies, world, id }
    }

    /// From the skeleton's flexion.
    pub fn posed(f: &Fig, root: [f32; 2], flex: &[f32]) -> Rig {
        let (root, angles) = rig_angles(&f.sk, root, flex);
        Rig::new(f, root, &angles)
    }

    pub fn step(&mut self, f: &Fig) {
        self.bodies.step(&self.world, &f.table, &f.settings, DT);
    }

    /// Every motor towards the zero pose at `w`, `zeta`.
    pub fn motors(&mut self, f: &Fig, w: f32, zeta: f32) {
        let n = f.spec.links.len();
        self.bodies.rig_targets(self.id, &vec![0.0; n], &vec![w; n], &vec![zeta; n]);
    }

    pub fn links(&self) -> Vec<Link> {
        self.bodies.rig_pose(self.id).iter().map(|p| Link { origin: p.origin_m, angle: p.angle_rad, vel: p.vel_m_s, spin: p.spin_rad_s }).collect()
    }
}

/// The rapier settings `Bodies::step` sets, for a world built by hand.
pub fn set_params(p: &mut rapier2d::prelude::IntegrationParameters, s: &Settings) {
    let slop = s.bodies.contact_slop_px * s.pixel_size_m;
    p.dt = DT;
    p.length_unit = 1.0;
    p.normalized_allowed_linear_error = slop;
    p.normalized_prediction_distance = 4.0 * slop;
    p.normalized_contact_recycle_distance = 10.0 * slop;
    p.normalized_max_linear_velocity = s.bodies.max_speed_m_s;
    p.num_solver_iterations = s.bodies.solver_iterations as usize;
    let spring = rapier2d::prelude::SpringCoefficients::new(s.bodies.contact_hz, s.bodies.contact_damping_ratio);
    p.contact_softness = spring;
    p.static_contact_softness = spring;
    p.max_ccd_substeps = s.bodies.max_ccd_substeps as usize;
}
