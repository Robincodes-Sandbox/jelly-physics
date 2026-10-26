//! Articulated rigs (ADR 0071, building ADR 0065 layer 4 and the calls ADR 0067 needs): a tree of links joined by
//! motored revolute joints, one rapier multibody per rig, in the same world as the bodies and the ground. Reduced
//! coordinates: a joint cannot drift apart, so a 0.45 kg hand holds whatever it holds without the chain stretching.
//!
//! Every link's frame has the same orientation as every other's in the rig's zero pose (all joint angles 0), so a
//! joint's angle is the child's rotation less the parent's, counter-clockwise positive. Masses, inertias, limits and
//! torque caps come from the spec in SI; the motors are rapier's implicit PD, acceleration-based, each capped at its
//! joint's torque. Forces and impulses go on for one tick and are reset after the step (`docs/learnings/rapier.md`).

use crate::Bodies;
use jp_base::dmath::{atan2, sin_cos};
use rapier2d::prelude::*;

/// The side view of a limb segment: two circles and the hull around them, in the link's frame, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundCone {
    pub a_m: [f32; 2],
    pub ra_m: f32,
    pub b_m: [f32; 2],
    pub rb_m: f32,
}

/// Points on the larger inner circle of a round cone's hull: the hull is within 0.4 % of the radius difference.
const CONE_ARC_POINTS: usize = 24;

impl RoundCone {
    /// The collider: the hull of both circles, as a round convex polygon whose border is the smaller radius.
    pub fn shape(&self) -> Option<SharedShape> {
        let (a, b) = (Vector::new(self.a_m[0], self.a_m[1]), Vector::new(self.b_m[0], self.b_m[1]));
        let r = self.ra_m.min(self.rb_m);
        let (big, rest, other) = if self.ra_m >= self.rb_m { (a, self.ra_m - r, b) } else { (b, self.rb_m - r, a) };
        if rest <= 1e-6 * r.max(1e-3) {
            return Some(SharedShape::capsule(a, b, r));
        }
        let mut points = vec![other];
        for k in 0..CONE_ARC_POINTS {
            let (s, c) = sin_cos(k as f32 * core::f32::consts::TAU / CONE_ARC_POINTS as f32);
            points.push(big + Vector::new(c, s) * rest);
        }
        SharedShape::round_convex_hull(&points, r)
    }

    /// The moment of inertia about `com_m` of `mass_kg` spread evenly over the shape, kg m^2.
    pub fn inertia_about(&self, mass_kg: f32, com_m: [f32; 2]) -> Option<f32> {
        let mp = self.shape()?.mass_properties(1.0);
        if mp.mass() <= 0.0 {
            return None;
        }
        let c = mp.local_com;
        let (dx, dy) = (c.x - com_m[0], c.y - com_m[1]);
        Some(mass_kg * (mp.principal_inertia() / mp.mass() + dx * dx + dy * dy))
    }
}

/// One link: where it hangs from its parent, its shape, mass and joint.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkSpec {
    /// An earlier link; None for the root, which must be link 0 and the only one.
    pub parent: Option<usize>,
    /// The joint's centre in the parent's frame, m.
    pub anchor_parent_m: [f32; 2],
    /// The joint's centre in this link's frame, m.
    pub anchor_child_m: [f32; 2],
    pub shape: RoundCone,
    pub mass_kg: f32,
    pub com_m: [f32; 2],
    /// About the centre of mass.
    pub inertia_kg_m2: f32,
    /// The joint's range, the child's rotation less the parent's.
    pub limits_rad: [f32; 2],
    /// The motor's peak torque.
    pub torque_n_m: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RigSpec {
    pub links: Vec<LinkSpec>,
    /// The links' surface against what they touch: friction averaged with the other side's, restitution the lesser.
    pub friction: f32,
    pub restitution: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RigId(pub u32);

/// A link as it is: its frame's origin and rotation, its centre of mass and how that moves.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct LinkPose {
    pub origin_m: [f32; 2],
    pub angle_rad: f32,
    pub com_m: [f32; 2],
    pub vel_m_s: [f32; 2],
    pub spin_rad_s: f32,
    /// The joint's angle, the rotation less the parent's; 0 for the root.
    pub joint_rad: f32,
}

pub(crate) struct Rig {
    pub(crate) id: RigId,
    pub(crate) links: Vec<RigidBodyHandle>,
    parents: Vec<Option<usize>>,
    com_m: Vec<[f32; 2]>,
    /// This tick's torque caps, from the spec until `rig_caps` sets them.
    caps: Vec<f32>,
    /// Joints whose motor tracks a target; the rest are limp.
    driven: Vec<bool>,
    /// Impulses waiting for the step, per link: linear N s, and angular N m s about the link's centre of mass.
    pending: Vec<([f32; 2], f32)>,
}

fn check(spec: &RigSpec) -> Result<(), String> {
    let finite = |v: &[f32]| v.iter().all(|x| x.is_finite());
    if spec.links.is_empty() || spec.links[0].parent.is_some() {
        return Err("rig: link 0 must be the root".into());
    }
    if !(finite(&[spec.friction, spec.restitution]) && spec.friction >= 0.0 && spec.restitution >= 0.0) {
        return Err("rig: friction and restitution must be finite and not negative".into());
    }
    for (i, l) in spec.links.iter().enumerate() {
        let parent_ok = if i == 0 { true } else { l.parent.is_some_and(|p| p < i) };
        let s = &l.shape;
        let ok = parent_ok
            && finite(&[l.anchor_parent_m[0], l.anchor_parent_m[1], l.anchor_child_m[0], l.anchor_child_m[1]])
            && finite(&[s.a_m[0], s.a_m[1], s.b_m[0], s.b_m[1], s.ra_m, s.rb_m, l.com_m[0], l.com_m[1]])
            && s.ra_m > 0.0
            && s.rb_m > 0.0
            && l.mass_kg.is_finite()
            && l.mass_kg > 0.0
            && l.inertia_kg_m2.is_finite()
            && l.inertia_kg_m2 > 0.0
            && finite(&l.limits_rad)
            && l.limits_rad[0] <= l.limits_rad[1]
            && l.torque_n_m.is_finite()
            && l.torque_n_m >= 0.0;
        if !ok {
            return Err(format!("rig: link {i}: a parent that is not earlier, or a value non-finite or out of range"));
        }
    }
    Ok(())
}

/// The frames' world poses (x, y, angle) for a root pose and joint angles, parents first.
fn place(spec: &RigSpec, root: [f32; 3], angles: &[f32]) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = Vec::with_capacity(spec.links.len());
    for (i, l) in spec.links.iter().enumerate() {
        let p = match l.parent {
            None => root,
            Some(p) => {
                let parent = out[p];
                let a = parent[2] + angles.get(i).copied().unwrap_or(0.0);
                let joint = turn(parent, l.anchor_parent_m);
                let (s, c) = sin_cos(a);
                let [u, v] = l.anchor_child_m;
                [joint[0] - (c * u - s * v), joint[1] - (s * u + c * v), a]
            }
        };
        out.push(p);
    }
    out
}

/// A point fixed in a frame (x, y, angle), in the world.
fn turn(frame: [f32; 3], p: [f32; 2]) -> [f32; 2] {
    let (s, c) = sin_cos(frame[2]);
    [frame[0] + c * p[0] - s * p[1], frame[1] + s * p[0] + c * p[1]]
}

/// A limp joint: a motor of no stiffness would hold the joint's speed at 0 up to its cap, so a limp motor has none.
fn joint(l: &LinkSpec) -> GenericJoint {
    let j = RevoluteJointBuilder::new()
        .local_anchor1(Vector::new(l.anchor_parent_m[0], l.anchor_parent_m[1]))
        .local_anchor2(Vector::new(l.anchor_child_m[0], l.anchor_child_m[1]))
        .limits(l.limits_rad)
        .motor_model(MotorModel::AccelerationBased)
        .motor_position(0.0, 0.0, 0.0)
        .motor_max_force(0.0)
        .contacts_enabled(false)
        .build();
    j.into()
}

impl Bodies {
    /// Adds a rig with its root frame at (x, y) turned by `root[2]`, its joints at `angles` (one per link, the root's
    /// ignored; missing are 0) clamped to their limits, at rest. Its links collide with the ground, the bodies and
    /// other rigs, not with each other.
    pub fn add_rig(&mut self, spec: &RigSpec, root: [f32; 3], angles: &[f32]) -> Result<RigId, String> {
        check(spec)?;
        let n = spec.links.len();
        let q: Vec<f32> = (0..n).map(|i| if i == 0 { 0.0 } else { angles.get(i).copied().unwrap_or(0.0).clamp(spec.links[i].limits_rad[0], spec.links[i].limits_rad[1]) }).collect();
        if !(root.iter().all(|v| v.is_finite()) && q.iter().all(|v| v.is_finite())) {
            return Err("rig: the root pose or an angle is not finite".into());
        }
        let frames = place(spec, root, &q);
        let mut links = Vec::with_capacity(n);
        for (l, f) in spec.links.iter().zip(&frames) {
            let shape = l.shape.shape().ok_or("rig: a link's shape has no hull")?;
            let props = MassProperties::new(Vector::new(l.com_m[0], l.com_m[1]), l.mass_kg, l.inertia_kg_m2);
            let (s, c) = sin_cos(f[2]);
            let rb = RigidBodyBuilder::dynamic().translation(Vector::new(f[0], f[1])).additional_mass_properties(props);
            let h = self.world.insert_body(rb);
            if let Some(rb) = self.world.bodies.get_mut(h) {
                rb.set_rotation(Rotation::from_cos_sin_unchecked(c, s), false);
            }
            let collider = ColliderBuilder::new(shape).density(0.0).friction(spec.friction).restitution(spec.restitution).restitution_combine_rule(CoefficientCombineRule::Min);
            self.world.insert_collider(collider, Some(h));
            links.push(h);
        }
        for (i, l) in spec.links.iter().enumerate().skip(1) {
            let p = l.parent.ok_or("rig: a link without a parent")?;
            self.world.insert_multibody_joint(links[p], links[i], joint(l)).ok_or("rig: the joint would close a loop")?;
        }
        // Rapier starts every joint coordinate at 0 and places the links from the root by forward kinematics, so the
        // angles go in as a displacement of the coordinates.
        if n > 1
            && let Some((mb, _)) = self.world.multibody_joints.get_mut(MultibodyJointHandle(links[1].0))
        {
            mb.set_self_contacts_enabled(false);
            let mut disp = vec![0.0; mb.ndofs()];
            for (i, h) in links.iter().enumerate().skip(1) {
                if let Some(link) = mb.links().find(|k| k.rigid_body_handle() == *h)
                    && let Some(d) = disp.get_mut(link.assembly_id())
                {
                    *d = q[i];
                }
            }
            mb.apply_displacements(&disp);
            mb.forward_kinematics(&self.world.bodies, true);
            mb.update_rigid_bodies(&mut self.world.bodies, true);
        }
        let id = RigId(self.next_rig);
        self.next_rig += 1;
        self.fresh.extend(links.iter().copied());
        let caps = spec.links.iter().map(|l| l.torque_n_m).collect();
        let parents = spec.links.iter().map(|l| l.parent).collect();
        let com_m = spec.links.iter().map(|l| l.com_m).collect();
        self.rigs.push(Rig { id, links, parents, com_m, caps, driven: vec![false; n], pending: vec![([0.0; 2], 0.0); n] });
        Ok(id)
    }

    fn rig(&self, id: RigId) -> Option<&Rig> {
        self.rigs.iter().find(|r| r.id == id)
    }

    /// Each joint's motor tracks `angles` (indexed by link, the root's unused) as a stable PD of natural frequency
    /// `w` rad/s and damping ratio `zeta`, under this tick's torque cap. A w of 0 leaves the joint limp. Wakes the rig.
    pub fn rig_targets(&mut self, id: RigId, angles: &[f32], w: &[f32], zeta: &[f32]) {
        let Some(r) = self.rigs.iter_mut().find(|r| r.id == id) else { return };
        for i in 1..r.links.len() {
            let (a, wi, z) = (angles.get(i).copied().unwrap_or(0.0), w.get(i).copied().unwrap_or(0.0), zeta.get(i).copied().unwrap_or(0.0));
            let (a, wi, z) = if a.is_finite() && wi.is_finite() && z.is_finite() { (a, wi.max(0.0), z.max(0.0)) } else { (0.0, 0.0, 0.0) };
            r.driven[i] = wi > 0.0;
            let cap = if r.driven[i] { r.caps[i] } else { 0.0 };
            if let Some((mb, k)) = self.world.multibody_joints.get_mut(MultibodyJointHandle(r.links[i].0))
                && let Some(link) = mb.link_mut(k)
            {
                link.joint.data.set_motor_position(JointAxis::AngX, a, wi * wi, 2.0 * z * wi);
                link.joint.data.set_motor_max_force(JointAxis::AngX, cap);
            }
        }
        if let Some(h) = r.links.first().copied() {
            self.world.wake_up(h, true);
        }
    }

    /// This tick's torque cap per joint, N m (indexed by link): weakness, injury, fatigue (ADR 0067). Takes effect at
    /// once and holds until set again.
    pub fn rig_caps(&mut self, id: RigId, caps_n_m: &[f32]) {
        let Some(r) = self.rigs.iter_mut().find(|r| r.id == id) else { return };
        for (i, c) in caps_n_m.iter().enumerate().skip(1).take(r.caps.len().saturating_sub(1)) {
            r.caps[i] = if c.is_finite() { c.max(0.0) } else { 0.0 };
            let cap = if r.driven[i] { r.caps[i] } else { 0.0 };
            if let Some((mb, k)) = self.world.multibody_joints.get_mut(MultibodyJointHandle(r.links[i].0))
                && let Some(link) = mb.link_mut(k)
            {
                link.joint.data.set_motor_max_force(JointAxis::AngX, cap);
            }
        }
    }

    /// A force through the root's centre of mass and a torque on it for the coming step: the root spring and the
    /// upright assist (ADR 0065).
    pub fn rig_root(&mut self, id: RigId, force_n: [f32; 2], torque_n_m: f32) {
        let Some(h) = self.rig(id).and_then(|r| r.links.first().copied()) else { return };
        if !(force_n.iter().all(|v| v.is_finite()) && torque_n_m.is_finite()) {
            return;
        }
        if let Some(rb) = self.world.bodies.get_mut(h) {
            rb.add_force(Vector::new(force_n[0], force_n[1]), true);
            rb.add_torque(torque_n_m, true);
            self.forced.push(h);
        }
    }

    /// An impulse `impulse_n_s` at the world point `point_m` on a link, and an angular impulse `angular_n_m_s` on it
    /// beside: recoil, a blast, a hit (ADR 0067). Summed over the tick and delivered by the coming step as a force
    /// held for that step, so the momentum it adds is exactly the impulse.
    pub fn rig_impulse(&mut self, id: RigId, link: usize, point_m: [f32; 2], impulse_n_s: [f32; 2], angular_n_m_s: f32) {
        if !(point_m.iter().chain(&impulse_n_s).all(|v| v.is_finite()) && angular_n_m_s.is_finite()) {
            return;
        }
        let Some(com) = self.rig_pose(id).get(link).map(|p| p.com_m) else { return };
        let Some(r) = self.rigs.iter_mut().find(|r| r.id == id) else { return };
        let (rx, ry) = (point_m[0] - com[0], point_m[1] - com[1]);
        let e = &mut r.pending[link];
        e.0[0] += impulse_n_s[0];
        e.0[1] += impulse_n_s[1];
        e.1 += rx * impulse_n_s[1] - ry * impulse_n_s[0] + angular_n_m_s;
    }

    /// A link's mass changed, kg: its inertia scales with it (the same shape, less of it), its centre of mass stays.
    pub fn rig_link_mass(&mut self, id: RigId, link: usize, mass_kg: f32) {
        let Some(r) = self.rig(id) else { return };
        let (Some(h), Some(com)) = (r.links.get(link).copied(), r.com_m.get(link).copied()) else { return };
        if !(mass_kg.is_finite() && mass_kg > 0.0) {
            return;
        }
        if let Some(rb) = self.world.bodies.get_mut(h) {
            let (m0, i0) = (rb.mass(), rb.mass_properties().local_mprops.principal_inertia());
            let inertia = if m0 > 0.0 { i0 * mass_kg / m0 } else { i0 };
            rb.set_additional_mass_properties(MassProperties::new(Vector::new(com[0], com[1]), mass_kg, inertia), true);
        }
    }

    /// Every link as it is, in the spec's order; empty for an unknown rig.
    pub fn rig_pose(&self, id: RigId) -> Vec<LinkPose> {
        let Some(r) = self.rig(id) else { return Vec::new() };
        let mut out: Vec<LinkPose> = Vec::with_capacity(r.links.len());
        for (i, h) in r.links.iter().enumerate() {
            let Some(rb) = self.world.bodies.get(*h) else { return Vec::new() };
            let (t, rot, v) = (rb.translation(), rb.rotation(), rb.linvel());
            let angle = atan2(rot.sin(), rot.cos());
            let com = turn([t.x, t.y, angle], r.com_m[i]);
            let joint_rad = r.parents[i].and_then(|p| out.get(p)).map_or(0.0, |p| wrap(angle - p.angle_rad));
            out.push(LinkPose { origin_m: [t.x, t.y], angle_rad: angle, com_m: com, vel_m_s: [v.x, v.y], spin_rad_s: rb.angvel(), joint_rad });
        }
        out
    }

    /// Takes a rig and its joints out of the world.
    pub fn remove_rig(&mut self, id: RigId) {
        let Some(i) = self.rigs.iter().position(|r| r.id == id) else { return };
        let r = self.rigs.remove(i);
        for h in r.links.iter().rev() {
            self.world.remove_body(*h);
        }
        self.fresh.retain(|h| !r.links.contains(h));
        self.forced.retain(|h| !r.links.contains(h));
    }

    pub fn rig_ids(&self) -> impl Iterator<Item = RigId> + '_ {
        self.rigs.iter().map(|r| r.id)
    }

    pub(crate) fn hash_rigs(&self, h: &mut jp_base::hash::StateHasher) {
        for id in self.rig_ids() {
            h.u64(u64::from(id.0));
            for p in self.rig_pose(id) {
                h.f32s(&[p.origin_m[0], p.origin_m[1], p.angle_rad, p.vel_m_s[0], p.vel_m_s[1], p.spin_rad_s]);
            }
        }
    }

    /// The tick's impulses as forces held over the step `dt`, through each link's centre of mass.
    pub(crate) fn rig_forces(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        for r in &mut self.rigs {
            for (h, e) in r.links.iter().zip(r.pending.iter_mut()) {
                if *e == ([0.0; 2], 0.0) {
                    continue;
                }
                if let Some(rb) = self.world.bodies.get_mut(*h) {
                    rb.add_force(Vector::new(e.0[0] / dt, e.0[1] / dt), true);
                    rb.add_torque(e.1 / dt, true);
                    self.forced.push(*h);
                }
                *e = ([0.0; 2], 0.0);
            }
        }
    }
}

/// An angle brought into -pi..pi.
fn wrap(a: f32) -> f32 {
    let (s, c) = sin_cos(a);
    atan2(s, c)
}
