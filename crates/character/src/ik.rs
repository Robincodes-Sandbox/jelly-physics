//! Planar inverse kinematics (ADR 0065 layer 3): the analytic two-bone solve that plants feet and puts hands on the
//! gun, and a short damped least squares for the spine (in place of the plan's CCD, which in eight passes brought
//! only 37 % of in-limit spine targets within 1 cm; this brings 99 %). Angles in radians, counter-clockwise, from +x.

use jp_base::dmath::{acos, atan2, sin_cos, sqrt};

/// How far inside the ends of its reach a two-bone target is pulled, m. At full stretch and fully folded the middle
/// joint's angle has no derivative in the target, so the solve stays this far short of both and calls them unreached.
pub const REACH_MARGIN_M: f32 = 1e-4;

/// The spine solve's ceiling on iterations (the plan's eight).
pub const SPINE_ITERS: usize = 8;

/// A tip this close to its target ends the spine solve early, m.
pub const SPINE_CLOSE_M: f32 = 1e-4;

/// `x` brought into [-pi, pi).
pub fn wrap_pi(x: f32) -> f32 {
    const PI: f32 = core::f32::consts::PI;
    if !x.is_finite() {
        return 0.0;
    }
    x - 2.0 * PI * jp_base::dmath::floor((x + PI) / (2.0 * PI))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoBone {
    /// The first bone's world angle.
    pub a1: f32,
    /// The second bone's angle from the first.
    pub a2: f32,
    /// Whether the target was inside the reach (less [`REACH_MARGIN_M`] at both ends); if not, the chain points at it
    /// as far or as near as it goes.
    pub reached: bool,
}

/// Bones `l1` and `l2` from a root joint at the origin to `target`. `bend` +1 turns the second bone counter-clockwise
/// from the first, -1 clockwise. Never NaN: a target at the root or a non-finite one points the chain along +x.
pub fn two_bone(l1: f32, l2: f32, target: [f32; 2], bend: f32) -> TwoBone {
    if !(l1.is_finite() && l2.is_finite() && l1 > 0.0 && l2 > 0.0 && target[0].is_finite() && target[1].is_finite()) {
        return TwoBone { a1: 0.0, a2: 0.0, reached: false };
    }
    let d = sqrt(target[0] * target[0] + target[1] * target[1]);
    let lo = (l1 - l2).abs() + REACH_MARGIN_M;
    let hi = (l1 + l2 - REACH_MARGIN_M).max(lo);
    let reached = d >= lo && d <= hi;
    let dc = d.clamp(lo, hi);
    let aim = if d > 0.0 { atan2(target[1], target[0]) } else { 0.0 };
    let a2 = bend.signum() * acos((dc * dc - l1 * l1 - l2 * l2) / (2.0 * l1 * l2));
    let (s2, c2) = sin_cos(a2);
    let a1 = aim - atan2(l2 * s2, l1 + l2 * c2);
    TwoBone { a1, a2, reached }
}

/// Where a two-bone chain from the origin ends.
pub fn two_bone_tip(l1: f32, l2: f32, s: &TwoBone) -> [f32; 2] {
    let (s1, c1) = sin_cos(s.a1);
    let (s12, c12) = sin_cos(s.a1 + s.a2);
    [l1 * c1 + l2 * c12, l1 * s1 + l2 * s12]
}

/// The joints of a chain from `base`: `angles[i]` is bone i's angle from bone i-1 (bone 0's from `base_angle`).
/// Writes each bone's start into `out`, then the tip.
fn chain(base: [f32; 2], base_angle: f32, lengths: &[f32], angles: &[f32], out: &mut Vec<[f32; 2]>) {
    out.clear();
    out.push(base);
    let (mut p, mut a) = (base, base_angle);
    for (l, q) in lengths.iter().zip(angles) {
        a += q;
        let (s, c) = sin_cos(a);
        p = [p[0] + l * c, p[1] + l * s];
        out.push(p);
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

/// Damped least squares, m: the damping keeps a step finite near a straight or folded chain.
pub const DLS_DAMPING_M: f32 = 0.02;

/// Damped least squares (Wampler 1986; Buss, "Introduction to inverse kinematics", 2004): up to `iters` steps (at
/// most [`SPINE_ITERS`]) of dq = J^T (J J^T + lambda^2 I)^-1 e, each clamped to the limits and halved up to four times
/// until the tip comes closer; a step that cannot is not taken, so the distance never grows.
pub fn dls(base: [f32; 2], base_angle: f32, lengths: &[f32], angles: &mut [f32], limits: &[(f32, f32)], target: [f32; 2], iters: usize) -> f32 {
    let n = lengths.len().min(angles.len()).min(limits.len());
    let mut pts = Vec::with_capacity(n + 1);
    chain(base, base_angle, &lengths[..n], &angles[..n], &mut pts);
    if !(target[0].is_finite() && target[1].is_finite()) || n == 0 {
        return pts.last().map_or(0.0, |&t| if target[0].is_finite() && target[1].is_finite() { dist(t, target) } else { f32::INFINITY });
    }
    let mut d = dist(pts[n], target);
    let mut trial = angles[..n].to_vec();
    for _ in 0..iters.min(SPINE_ITERS) {
        if d < SPINE_CLOSE_M {
            break;
        }
        let tip = pts[n];
        let e = [target[0] - tip[0], target[1] - tip[1]];
        // J's column i is the tip's velocity per unit turn of joint i: the lever from the joint, turned a quarter. A
        // joint at a limit that the step pushes further is taken out and the step solved again without it.
        let mut cols: Vec<[f32; 2]> = (0..n).map(|i| [-(tip[1] - pts[i][1]), tip[0] - pts[i][0]]).collect();
        let mut y = [0.0f32; 2];
        for _ in 0..=n {
            let l2 = DLS_DAMPING_M * DLS_DAMPING_M;
            let (mut a, mut b, mut c) = (l2, 0.0, l2);
            for j in &cols {
                a += j[0] * j[0];
                b += j[0] * j[1];
                c += j[1] * j[1];
            }
            let det = a * c - b * b;
            if !(det.is_finite() && det > 0.0) {
                return d;
            }
            y = [(c * e[0] - b * e[1]) / det, (a * e[1] - b * e[0]) / det];
            let pinned = (0..n).find(|&i| {
                let dq = cols[i][0] * y[0] + cols[i][1] * y[1];
                cols[i] != [0.0, 0.0] && ((angles[i] >= limits[i].1 && dq > 0.0) || (angles[i] <= limits[i].0 && dq < 0.0))
            });
            match pinned {
                Some(i) => cols[i] = [0.0, 0.0],
                None => break,
            }
        }
        let mut scale = 1.0;
        let mut better = false;
        for _ in 0..5 {
            for i in 0..n {
                trial[i] = (angles[i] + scale * (cols[i][0] * y[0] + cols[i][1] * y[1])).clamp(limits[i].0, limits[i].1);
            }
            chain(base, base_angle, &lengths[..n], &trial, &mut pts);
            let dt = dist(pts[n], target);
            if dt < d {
                d = dt;
                angles[..n].copy_from_slice(&trial);
                better = true;
                break;
            }
            scale *= 0.5;
        }
        if !better {
            chain(base, base_angle, &lengths[..n], &angles[..n], &mut pts);
            break;
        }
    }
    d
}
