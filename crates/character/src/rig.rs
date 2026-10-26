//! The skeleton as a jp-bodies rig (ADR 0065 layer 4, ADR 0071), and the root spring that ties its pelvis to the
//! controller's box.
//!
//! Each segment is a link whose frame has its origin at the segment's proximal end and, in the zero pose, no rotation,
//! so a rig joint's angle is the skeleton's flexion times the joint's sign and a link's rotation is its segment's
//! world angle less the zero pose's.

use crate::data::{RigParams, Tone};
use crate::skeleton::{Pose2, Skeleton};
use jp_base::dmath::sin_cos;
use jp_bodies::{LinkPose, LinkSpec, RigSpec, RoundCone};

/// Each segment's world angle in the zero pose.
pub fn zero_angles(sk: &Skeleton) -> Vec<f32> {
    sk.pose([0.0, 0.0], &[]).iter().map(|p| p.a).collect()
}

fn sign(sk: &Skeleton, i: usize) -> f32 {
    sk.joints.get(i).and_then(|j| j.as_ref()).map_or(1.0, |j| j.flex)
}

/// The skeleton's segments as links: shapes and centres of mass from the table, inertia of the shape filled evenly.
pub fn rig_spec(sk: &Skeleton, params: &RigParams) -> Result<RigSpec, String> {
    let zero = sk.pose([0.0, 0.0], &[]);
    let mut links = Vec::with_capacity(sk.segments.len());
    for (i, s) in sk.segments.iter().enumerate() {
        let local = |p: [f32; 2]| [p[0] - zero[i].x, p[1] - zero[i].y];
        let (a, ra, b, rb) = sk.circles(i, &zero[i]);
        let shape = RoundCone { a_m: local(a), ra_m: ra, b_m: local(b), rb_m: rb };
        let com_m = local(zero[i].along(s.com * s.length_m));
        let inertia_kg_m2 = shape.inertia_about(s.mass_kg, com_m).ok_or_else(|| format!("rig: segment {}: no shape", s.name))?;
        let (anchor_parent_m, limits_rad, torque_n_m) = match (s.parent, sk.joints.get(i).and_then(|j| j.as_ref())) {
            (Some(p), Some(j)) => {
                let at = zero[p].along(s.attach * sk.segments[p].length_m);
                let (lo, hi) = (j.flex * j.min_rad, j.flex * j.max_rad);
                ([at[0] - zero[p].x, at[1] - zero[p].y], [lo.min(hi), lo.max(hi)], j.torque_n_m)
            }
            (None, _) => ([0.0; 2], [0.0; 2], 0.0),
            (Some(_), None) => return Err(format!("rig: segment {} has a parent and no joint", s.name)),
        };
        links.push(LinkSpec { parent: s.parent, anchor_parent_m, anchor_child_m: [0.0; 2], shape, mass_kg: s.mass_kg, com_m, inertia_kg_m2, limits_rad, torque_n_m });
    }
    Ok(RigSpec { links, friction: params.friction, restitution: params.restitution })
}

/// The rig's root pose and joint angles for the pelvis's proximal end at `root` and the skeleton's flexion `flex`
/// (its root entry turning the whole body).
pub fn rig_angles(sk: &Skeleton, root: [f32; 2], flex: &[f32]) -> ([f32; 3], Vec<f32>) {
    let q = |i: usize| flex.get(i).copied().unwrap_or(0.0);
    let angles = (0..sk.segments.len()).map(|i| if i == 0 { 0.0 } else { sign(sk, i) * q(i) }).collect();
    ([root[0], root[1], q(0)], angles)
}

/// The skeleton's flexion from a rig's pose: the inverse of [`rig_angles`].
pub fn flex_of(sk: &Skeleton, links: &[LinkPose]) -> Vec<f32> {
    links.iter().enumerate().map(|(i, l)| if i == 0 { l.angle_rad } else { l.joint_rad / sign(sk, i) }).collect()
}

/// The segments placed as the rig has them.
pub fn poses_of(sk: &Skeleton, links: &[LinkPose]) -> Vec<Pose2> {
    zero_angles(sk).iter().zip(links).map(|(a0, l)| Pose2 { x: l.origin_m[0], y: l.origin_m[1], a: a0 + l.angle_rad }).collect()
}

/// The root spring and the upright assist (ADR 0065 layer 4): what goes on the pelvis, and what goes back on the box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RootWrench {
    /// On the pelvis, through its centre of mass, N; the box takes the opposite.
    pub force_n: [f32; 2],
    pub torque_n_m: f32,
    /// The spring is at its cap on either axis.
    pub saturated: bool,
}

/// The velocity of a point fixed in a link, from its centre of mass's motion.
fn point_velocity(l: &LinkPose, p: [f32; 2]) -> [f32; 2] {
    let (rx, ry) = (p[0] - l.com_m[0], p[1] - l.com_m[1]);
    [l.vel_m_s[0] - l.spin_rad_s * ry, l.vel_m_s[1] + l.spin_rad_s * rx]
}

/// The spring from the pelvis's hip point (its frame's origin) towards the box's hip point `hip_m`, moving at `v_m_s`,
/// for a body of `mass_kg`, capped by the tone; the assist turns the pelvis's rotation (0 upright) back to `upright_rad`.
pub fn root_wrench(params: &RigParams, tone: &Tone, mass_kg: f32, pelvis: &LinkPose, hip_m: [f32; 2], v_m_s: [f32; 2], upright_rad: f32) -> RootWrench {
    let (k, c) = (mass_kg * params.root_w_rad_s * params.root_w_rad_s, 2.0 * params.root_zeta * mass_kg * params.root_w_rad_s);
    let v = point_velocity(pelvis, pelvis.origin_m);
    let mut force_n = [0.0; 2];
    let mut saturated = false;
    for a in 0..2 {
        let f = k * (hip_m[a] - pelvis.origin_m[a]) + c * (v_m_s[a] - v[a]);
        let cap = tone.root_n[a];
        saturated |= cap > 0.0 && f.abs() >= cap;
        force_n[a] = f.clamp(-cap, cap);
    }
    let (s, co) = sin_cos(upright_rad - pelvis.angle_rad);
    let err = jp_base::dmath::atan2(s, co);
    let tau = params.assist_kp_n_m_rad * err - params.assist_kd_n_m_s_rad * pelvis.spin_rad_s;
    let torque_n_m = tau.clamp(-tone.assist_n_m, tone.assist_n_m);
    let ok = force_n.iter().all(|f| f.is_finite()) && torque_n_m.is_finite();
    if ok { RootWrench { force_n, torque_n_m, saturated } } else { RootWrench::default() }
}
