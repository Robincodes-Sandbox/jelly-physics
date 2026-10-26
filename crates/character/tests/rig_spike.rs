//! Plan step 4's spike (pixel-game-4#11, ADR 0071): the 16-link figure as one rapier multibody (jp-bodies' rig) and
//! as bodies joined by impulse revolute joints (raw rapier, the same shapes, masses, limits and solver settings),
//! dropped limp from 1 m onto rock and held standing by motors alone. Prints the numbers; asserts only that each
//! variant ran finite. `cargo test --release -p jp-character --test rig_spike -- --nocapture`.

mod rigkit;

use jp_character::rig::{rig_angles, rig_spec};
use rapier2d::prelude::*;
use rigkit::*;
use std::time::Instant;

/// The impulse-joint variant: one body per segment, a revolute impulse joint per joint, links not touching each other.
struct Chain {
    world: PhysicsWorld,
    links: Vec<RigidBodyHandle>,
    joints: Vec<Option<ImpulseJointHandle>>,
}

fn chain(f: &Fig, root: [f32; 3], angles: &[f32]) -> Chain {
    let mut world = PhysicsWorld::new();
    let rock = Group::GROUP_2;
    let ground = ColliderBuilder::cuboid(50.0, FLOOR_M / 2.0)
        .translation(Vector::new(0.0, FLOOR_M / 2.0))
        .friction(ROCK_MU)
        .restitution(ROCK_E)
        .collision_groups(InteractionGroups::new(rock, Group::ALL, InteractionTestMode::And));
    world.insert_collider(ground, None);
    let frames = frames(&f.spec, root, angles);
    let mut links = Vec::new();
    for (l, fr) in f.spec.links.iter().zip(&frames) {
        let props = MassProperties::new(Vector::new(l.com_m[0], l.com_m[1]), l.mass_kg, l.inertia_kg_m2);
        let rb = RigidBodyBuilder::dynamic().translation(Vector::new(fr[0], fr[1])).rotation(fr[2]).additional_mass_properties(props);
        let h = world.insert_body(rb);
        let groups = InteractionGroups::new(Group::GROUP_1, Group::ALL ^ Group::GROUP_1, InteractionTestMode::And);
        let c = ColliderBuilder::new(l.shape.shape().unwrap())
            .density(0.0)
            .friction(f.spec.friction)
            .restitution(f.spec.restitution)
            .restitution_combine_rule(CoefficientCombineRule::Min)
            .collision_groups(groups);
        world.insert_collider(c, Some(h));
        links.push(h);
    }
    let mut joints = vec![None];
    for l in f.spec.links.iter().skip(1) {
        let j = RevoluteJointBuilder::new()
            .local_anchor1(Vector::new(l.anchor_parent_m[0], l.anchor_parent_m[1]))
            .local_anchor2(Vector::new(l.anchor_child_m[0], l.anchor_child_m[1]))
            .limits(l.limits_rad)
            .motor_model(MotorModel::AccelerationBased)
            .motor_position(0.0, 0.0, 0.0)
            .motor_max_force(0.0)
            .contacts_enabled(false);
        let p = l.parent.unwrap();
        let i = joints.len();
        joints.push(Some(world.insert_impulse_joint(links[p], links[i], j)));
    }
    set_params(&mut world.integration_parameters, &f.settings);
    world.gravity = Vector::new(0.0, -f.settings.gravity_m_s2);
    Chain { world, links, joints }
}

impl Chain {
    fn motors(&mut self, f: &Fig, w: f32, zeta: f32) {
        for (i, h) in self.joints.iter().enumerate() {
            let Some(h) = h else { continue };
            if let Some(j) = self.world.impulse_joints.get_mut(*h, true) {
                j.data.set_motor_position(JointAxis::AngX, 0.0, w * w, 2.0 * zeta * w);
                j.data.set_motor_max_force(JointAxis::AngX, f.spec.links[i].torque_n_m);
            }
        }
    }

    fn links(&self) -> Vec<Link> {
        self.links
            .iter()
            .map(|h| {
                let rb = &self.world.bodies[*h];
                let (t, r) = (rb.translation(), rb.rotation());
                Link { origin: [t.x, t.y], angle: r.angle(), vel: [rb.linvel().x, rb.linvel().y], spin: rb.angvel() }
            })
            .collect()
    }
}

struct Run {
    accel: f32,
    rise_j: f32,
    limit_deg: f32,
    gap_mm: f32,
    lowest_m: f32,
    stood_s: f32,
    ms: f32,
}

fn report(name: &str, r: &Run) {
    println!(
        "{name:>10}: free-fall {:.3} m/s2, limp drop: largest energy rise {:.4} J, limit overshoot {:.2} deg, joint gap {:.3} mm, lowest {:.4} m (floor {FLOOR_M}); motors alone stood {:.2} s; {:.3} ms a tick",
        r.accel, r.rise_j, r.limit_deg, r.gap_mm, r.lowest_m, r.stood_s, r.ms
    );
}

/// Fallen: the pelvis's hip point 0.25 m below where it stood.
const FALLEN_M: f32 = 0.25;
const STAND_S: f32 = 10.0;

fn run_multibody(f: &Fig) -> Run {
    // Free fall, high up.
    let mut r = Rig::new(f, [3.0, 20.0, 0.0], &[]);
    let v0 = com_motion(f, &r.links()).1[1];
    let n = 30;
    for _ in 0..n {
        r.step(f);
    }
    let accel = -(com_motion(f, &r.links()).1[1] - v0) / (n as f32 * DT);
    // Limp drop from 1 m.
    let mut r = Rig::new(f, drop_root(f, 1.0), &[]);
    let (mut e0, mut rise, mut lim, mut gap, mut low) = (energy(f, &r.links()), 0.0f32, 0.0f32, 0.0f32, f32::INFINITY);
    let t = Instant::now();
    for _ in 0..180 {
        r.step(f);
        let l = r.links();
        let e = energy(f, &l);
        rise = rise.max(e - e0);
        e0 = e;
        lim = lim.max(limit_overshoot(f, &l));
        gap = gap.max(joint_gap(f, &l));
        low = low.min(lowest(f, &l));
    }
    let ms = t.elapsed().as_secs_f32() * 1000.0 / 180.0;
    // Standing on motors.
    let mut r = Rig::new(f, stand_root(f), &[]);
    r.motors(f, 25.0, 1.0);
    let h0 = r.links()[0].origin[1];
    let mut stood = STAND_S;
    for k in 0..(STAND_S / DT) as usize {
        r.motors(f, 25.0, 1.0);
        r.step(f);
        if r.links()[0].origin[1] < h0 - FALLEN_M {
            stood = k as f32 * DT;
            break;
        }
    }
    Run { accel, rise_j: rise, limit_deg: lim, gap_mm: gap * 1000.0, lowest_m: low, stood_s: stood, ms }
}

fn run_chain(f: &Fig) -> Run {
    let step = |c: &mut Chain| c.world.step();
    let (root, angles) = rig_angles(&f.sk, [3.0, 20.0], &[]);
    let mut c = chain(f, root, &angles);
    let v0 = com_motion(f, &c.links()).1[1];
    let n = 30;
    for _ in 0..n {
        step(&mut c);
    }
    let accel = -(com_motion(f, &c.links()).1[1] - v0) / (n as f32 * DT);
    let (root, angles) = (drop_root(f, 1.0), vec![0.0; f.spec.links.len()]);
    let mut c = chain(f, root, &angles);
    let (mut e0, mut rise, mut lim, mut gap, mut low) = (energy(f, &c.links()), 0.0f32, 0.0f32, 0.0f32, f32::INFINITY);
    let t = Instant::now();
    for _ in 0..180 {
        step(&mut c);
        let l = c.links();
        let e = energy(f, &l);
        rise = rise.max(e - e0);
        e0 = e;
        lim = lim.max(limit_overshoot(f, &l));
        gap = gap.max(joint_gap(f, &l));
        low = low.min(lowest(f, &l));
    }
    let ms = t.elapsed().as_secs_f32() * 1000.0 / 180.0;
    let mut c = chain(f, stand_root(f), &angles);
    c.motors(f, 25.0, 1.0);
    let h0 = c.links()[0].origin[1];
    let mut stood = STAND_S;
    for k in 0..(STAND_S / DT) as usize {
        step(&mut c);
        if c.links()[0].origin[1] < h0 - FALLEN_M {
            stood = k as f32 * DT;
            break;
        }
    }
    Run { accel, rise_j: rise, limit_deg: lim, gap_mm: gap * 1000.0, lowest_m: low, stood_s: stood, ms }
}

#[test]
fn spike_multibody_against_impulse_joints() {
    let f = Fig::new();
    assert_eq!(f.spec.links.len(), 16);
    let _ = rig_spec;
    let m = run_multibody(&f);
    let c = run_chain(&f);
    report("multibody", &m);
    report("impulse", &c);
    for r in [&m, &c] {
        assert!([r.accel, r.rise_j, r.limit_deg, r.gap_mm, r.lowest_m, r.stood_s].iter().all(|v| v.is_finite()));
    }
}
