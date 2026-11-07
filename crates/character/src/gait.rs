//! The upright figure (docs/plans/characters.md): legs and arms posed each tick from the skeleton, in the figure's own
//! frame (origin the feet, x forward, y up). The gait's phase runs by distance walked, so a planted foot keeps its
//! place on the ground while the hip passes over it; each foot's target is the ground under it, reached from the hip
//! by the two-bone IK, and the hip comes down when a foot is lower. The arms swing against the legs or point at the
//! aim. In the air the legs tuck. Kinematic: nothing here is a force (the rig, ADR 0065 layer 4, will be).

use crate::Character;
use crate::ik::{two_bone, wrap_pi};
use crate::skeleton::Pose2;
use jp_base::dmath::{DEG, atan, floor, sin_cos, sqrt};

/// How much of the leg's reach the standing hip uses: a knee locked straight is the IK's singular point, so the
/// standing knee keeps a few degrees (about 10 at 0.985).
pub const REACH_SHARE: f32 = 0.985;

/// The crouched hip's height over the ankle as a share of the leg's length.
pub const CROUCH_SHARE: f32 = 0.6;

/// The stride's opening at which the phase stops speeding up: below it a foot slides a little rather than the legs
/// cycling ever faster at a creep.
pub const OPEN_FLOOR: f32 = 0.2;

/// The widest the stride opens, a share of the walking stride: the run's stride is longer.
pub const OPEN_MAX: f32 = 1.5;

/// The standing feet's spread fore and aft of the hip, a share of the height.
pub const STANCE_SHARE: f32 = 0.025;

/// The segments by role, near (0) and far (1).
#[derive(Clone, Debug)]
pub struct Parts {
    pub abdomen: usize,
    pub thorax: usize,
    pub upper_arm: [usize; 2],
    pub forearm: [usize; 2],
    pub hand: [usize; 2],
    pub thigh: [usize; 2],
    pub shank: [usize; 2],
    pub foot: [usize; 2],
}

/// The legs' measures and the parts, from the skeleton.
#[derive(Clone, Debug)]
pub struct Rig {
    pub parts: Parts,
    pub thigh_m: f32,
    pub shank_m: f32,
    /// The ankle over the sole standing, m.
    pub ankle_m: f32,
    /// The foot's world angle standing on the level.
    pub foot_rad: f32,
}

/// Where the gait is: the phase of the near leg, 0 to 1 a cycle (0 its foot planted furthest forward), and how far
/// the stride is open, 0 standing to [`OPEN_MAX`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gait {
    pub phase: f32,
    pub open: f32,
}

/// What the arms do: hang and swing with the gait, or point along an angle in the figure's frame (0 forward).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arms {
    Swing,
    Aim(f32),
}

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Gait {
    /// After moving `dx_m` along the ground (forward positive, in the figure's frame) at speed `v_m_s`, with the
    /// walk's speed and stride and the time constant. Walking backward runs the phase backward, so the planted foot
    /// still keeps its place.
    pub fn advance(&mut self, dx_m: f32, v_m_s: f32, walk_m_s: f32, stride_m: f32, tau_s: f32, dt: f32) {
        let want = if v_m_s.is_finite() && walk_m_s > 0.0 { (v_m_s.abs() / walk_m_s).min(OPEN_MAX) } else { 0.0 };
        self.open += (want - self.open) * (dt / tau_s.max(dt)).min(1.0);
        if dx_m.is_finite() && stride_m > 0.0 {
            let p = self.phase + dx_m / (self.open.max(OPEN_FLOOR) * stride_m);
            let p = p - floor(p);
            self.phase = if (0.0..1.0).contains(&p) { p } else { 0.0 };
        }
    }
}

impl Rig {
    pub fn new(ch: &Character) -> Result<Rig, String> {
        let sk = &ch.skeleton;
        let at = |n: &str| sk.index(n).ok_or_else(|| format!("character: the gait needs a segment `{n}`"));
        let pair = |a: &str, b: &str| -> Result<[usize; 2], String> { Ok([at(a)?, at(b)?]) };
        let parts = Parts {
            abdomen: at("abdomen")?,
            thorax: at("thorax")?,
            upper_arm: pair("upper_arm_l", "upper_arm_r")?,
            forearm: pair("forearm_l", "forearm_r")?,
            hand: pair("hand_l", "hand_r")?,
            thigh: pair("thigh_l", "thigh_r")?,
            shank: pair("shank_l", "shank_r")?,
            foot: pair("foot_l", "foot_r")?,
        };
        let stand = sk.standing();
        let foot = stand[parts.foot[0]];
        Ok(Rig { thigh_m: sk.segments[parts.thigh[0]].length_m, shank_m: sk.segments[parts.shank[0]].length_m, ankle_m: foot.y, foot_rad: foot.a, parts })
    }

    pub fn leg_m(&self) -> f32 {
        self.thigh_m + self.shank_m
    }

    /// The upright pose in the figure's frame: the root (the hip) and the joint angles. `ground(x)` is the ground's
    /// height at x, both in the frame; `lift_m` and `stride_m` the gait's; `lean_rad` the trunk's forward lean.
    #[allow(clippy::too_many_arguments)]
    pub fn upright(&self, ch: &Character, gait: Gait, ground: impl Fn(f32) -> f32, arms: Arms, crouch: bool, air: bool, lean_rad: f32) -> ([f32; 2], Vec<f32>) {
        let sk = &ch.skeleton;
        let f = &ch.figure;
        let p = &self.parts;
        let mut q = vec![0.0f32; sk.segments.len()];
        let leg = self.leg_m();
        let reach = leg * REACH_SHARE;
        let stand = sk.height_m * STANCE_SHARE * (1.0 - gait.open.min(1.0));
        let amp = gait.open * f.stride_m / 4.0;
        let mut feet = [[0.0f32; 3]; 2];
        for (i, foot) in feet.iter_mut().enumerate() {
            let phi = (gait.phase + 0.5 * i as f32).fract();
            let spread = if i == 0 { stand } else { -stand };
            let (x, lift) = if phi < 0.5 {
                (amp * (1.0 - 4.0 * phi), 0.0)
            } else {
                let u = (phi - 0.5) * 2.0;
                (amp * (2.0 * smooth(u) - 1.0), f.lift_m * gait.open.min(1.0) * jp_base::dmath::sin(u * core::f32::consts::PI))
            };
            let x = x + spread;
            let (y0, y1) = (ground(x - 0.05 * leg), ground(x + 0.05 * leg));
            let slope = atan((y1 - y0) / (0.1 * leg));
            *foot = [x, ground(x) + lift + self.ankle_m, slope];
        }
        let top = if crouch { self.ankle_m + leg * CROUCH_SHARE } else { self.ankle_m + reach };
        let hip_x = 0.0;
        let mut hip_y = top + ground(0.0);
        for foot in &feet {
            let dx = (foot[0] - hip_x).abs().min(reach);
            hip_y = hip_y.min(foot[1] + sqrt(reach * reach - dx * dx));
        }
        hip_y = hip_y.max(feet[0][1].max(feet[1][1]) + leg * (1.0 - REACH_SHARE));
        q[p.abdomen] = lean_rad;
        let pelvis_a = core::f32::consts::FRAC_PI_2;
        for i in 0..2 {
            let (thigh, shank, foot) = (p.thigh[i], p.shank[i], p.foot[i]);
            if air {
                let k = [1.0, 1.4][i];
                q[thigh] = 30.0 * DEG * k;
                q[shank] = 50.0 * DEG * k;
                q[foot] = -10.0 * DEG;
                continue;
            }
            let t = [feet[i][0] - hip_x, feet[i][1] - hip_y];
            let s = two_bone(self.thigh_m, self.shank_m, t, -1.0);
            let (a_thigh, a_shank) = (s.a1, s.a1 + s.a2);
            q[thigh] = self.flex(ch, thigh, pelvis_a, a_thigh);
            q[shank] = self.flex(ch, shank, a_thigh, a_shank);
            q[foot] = self.flex(ch, foot, a_shank, self.foot_rad + feet[i][2]);
        }
        let swing = f.arm_swing_deg * DEG * gait.open.min(1.0);
        let thorax_a = {
            sk.clamp(&mut q);
            sk.pose([hip_x, hip_y], &q)[p.thorax].a
        };
        for i in 0..2 {
            let (shoulder, elbow) = match (arms, air) {
                (Arms::Aim(a), _) => (self.flex(ch, p.upper_arm[i], thorax_a, a), 5.0 * DEG),
                (Arms::Swing, true) => ([70.0, 110.0][i] * DEG, 40.0 * DEG),
                (Arms::Swing, false) => {
                    let c = (2.0 * core::f32::consts::PI * gait.phase).cos();
                    let side = if i == 0 { -1.0 } else { 1.0 };
                    (side * swing * c, (10.0 + 15.0 * gait.open.min(1.0)) * DEG)
                }
            };
            q[p.upper_arm[i]] = shoulder;
            q[p.forearm[i]] = elbow;
        }
        sk.clamp(&mut q);
        ([hip_x, hip_y], q)
    }

    /// The joint angle that turns segment `i` to world angle `child_a` under a parent at `parent_a`.
    pub fn flex(&self, ch: &Character, i: usize, parent_a: f32, child_a: f32) -> f32 {
        let sign = ch.skeleton.joints[i].as_ref().map_or(1.0, |j| j.flex);
        sign * wrap_pi(child_a - parent_a - ch.skeleton.segments[i].rest_rad)
    }
}

/// Poses in the figure's frame put in the world: the frame's origin at `feet_m`, facing +x for `facing` above zero.
pub fn to_world(poses: &[Pose2], feet_m: [f32; 2], facing: f32) -> Vec<Pose2> {
    let f = if facing < 0.0 { -1.0 } else { 1.0 };
    poses.iter().map(|p| Pose2 { x: feet_m[0] + f * p.x, y: feet_m[1] + p.y, a: if f > 0.0 { p.a } else { core::f32::consts::PI - p.a } }).collect()
}

/// Poses turned by `angle` (counter-clockwise) about `about`.
pub fn turned(poses: &[Pose2], about: [f32; 2], angle: f32) -> Vec<Pose2> {
    let (s, c) = sin_cos(angle);
    poses
        .iter()
        .map(|p| {
            let (x, y) = (p.x - about[0], p.y - about[1]);
            Pose2 { x: about[0] + c * x - s * y, y: about[1] + s * x + c * y, a: p.a + angle }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ik::two_bone_tip;

    fn adult() -> (Character, Rig) {
        let ch = Character::builtin().expect("builtin");
        let rig = Rig::new(&ch).expect("rig");
        (ch, rig)
    }

    /// Where foot `i`'s ankle is in the pose, in the frame.
    fn ankle(ch: &Character, rig: &Rig, root: [f32; 2], q: &[f32], i: usize) -> [f32; 2] {
        let poses = ch.skeleton.pose(root, q);
        let a = poses[rig.parts.foot[i]];
        [a.x, a.y]
    }

    #[test]
    fn a_planted_foot_keeps_its_place_on_the_ground_while_the_hip_walks_over_it() {
        let (ch, rig) = adult();
        let mut g = Gait { phase: 0.02, open: 1.0 };
        let dt = 1.0 / 60.0;
        let v = ch.controller.walk_m_s;
        let (mut walked, mut first) = (0.0f32, None);
        let mut most = 0.0f32;
        // A quarter cycle of the near foot's stance: it stays where it was put down.
        for _ in 0..12 {
            let (root, q) = rig.upright(&ch, g, |_| 0.0, Arms::Swing, false, false, 0.0);
            let a = ankle(&ch, &rig, root, &q, 0);
            let world = [a[0] + walked, a[1]];
            let f = *first.get_or_insert(world);
            most = most.max((world[0] - f[0]).abs()).max((world[1] - f[1]).abs());
            walked += v * dt;
            g.advance(v * dt, v, v, ch.figure.stride_m, ch.figure.gait_tau_s, dt);
        }
        assert!(most < 0.01, "the planted ankle moved {most} m");
    }

    #[test]
    fn each_foot_reaches_the_ground_under_it_on_a_slope() {
        let (ch, rig) = adult();
        let slope = 0.3f32;
        for k in 0..20 {
            let g = Gait { phase: k as f32 / 20.0, open: 1.0 };
            let (root, q) = rig.upright(&ch, g, |x| slope * x, Arms::Swing, false, false, 0.0);
            let phase = [g.phase, (g.phase + 0.5).fract()];
            for (i, phi) in phase.iter().enumerate() {
                if *phi >= 0.5 {
                    continue;
                }
                let a = ankle(&ch, &rig, root, &q, i);
                let want = slope * a[0] + rig.ankle_m;
                assert!((a[1] - want).abs() < 0.02, "phase {phi}: ankle {a:?}, ground wants {want}");
            }
        }
    }

    #[test]
    fn the_two_bone_solve_puts_the_ankle_on_its_target_within_reach() {
        let (_, rig) = adult();
        let t = [0.2, -0.75];
        let s = two_bone(rig.thigh_m, rig.shank_m, t, -1.0);
        let tip = two_bone_tip(rig.thigh_m, rig.shank_m, &s);
        assert!(s.reached && (tip[0] - t[0]).abs() < 1e-4 && (tip[1] - t[1]).abs() < 1e-4);
        // The knee bends forward: the shank turns clockwise from the thigh.
        assert!(s.a2 < 0.0);
    }

    #[test]
    fn the_arms_point_at_the_aim() {
        let (ch, rig) = adult();
        for aim in [-0.6f32, 0.0, 0.7] {
            let (root, q) = rig.upright(&ch, Gait::default(), |_| 0.0, Arms::Aim(aim), false, false, 0.0);
            let poses = ch.skeleton.pose(root, &q);
            let a = poses[rig.parts.upper_arm[0]].a;
            assert!(wrap_pi(a - aim).abs() < 1e-3, "aim {aim}: the arm points at {a}");
        }
    }
}
