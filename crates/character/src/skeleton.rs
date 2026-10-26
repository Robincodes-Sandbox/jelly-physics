//! The skeleton (ADR 0065): segments in a tree from the pelvis, their joints' limits, forward kinematics and the
//! centre of mass. Planar, metres and radians, y up, facing +x; [`mirror`] turns a pose to face -x.

use crate::data::File;
use jp_base::dmath::{DEG, sin_cos};

/// Which side of the body a segment is on, seen facing +x: far limbs draw a step lighter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Centre,
    Near,
    Far,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub name: String,
    /// None for the root.
    pub parent: Option<usize>,
    /// Where on the parent this one's proximal end sits, 0 its proximal end to 1 its distal.
    pub attach: f32,
    pub rest_rad: f32,
    pub length_m: f32,
    pub mass_kg: f32,
    /// The centre of mass as a fraction of the length from the proximal end.
    pub com: f32,
    /// The round cone's radius at the proximal and distal ends, m.
    pub radius_m: [f32; 2],
    pub side: Side,
    /// Nothing hangs from it (head, hands, feet): its distal circle sits inside the bone, its tip on the bone's end.
    pub terminal: bool,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub name: String,
    pub min_rad: f32,
    pub max_rad: f32,
    /// +1 when flexion turns the child counter-clockwise facing +x, -1 clockwise.
    pub flex: f32,
    pub torque_n_m: f32,
}

/// A segment placed: its proximal end and its direction's world angle.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pose2 {
    pub x: f32,
    pub y: f32,
    pub a: f32,
}

impl Pose2 {
    pub fn dir(&self) -> [f32; 2] {
        let (s, c) = sin_cos(self.a);
        [c, s]
    }

    /// The point `s` metres along the segment from its proximal end.
    pub fn along(&self, s: f32) -> [f32; 2] {
        let d = self.dir();
        [self.x + s * d[0], self.y + s * d[1]]
    }
}

#[derive(Clone, Debug)]
pub struct Skeleton {
    pub height_m: f32,
    pub segments: Vec<Segment>,
    /// By segment; None for the root.
    pub joints: Vec<Option<Joint>>,
}

/// How far the mass of the segments may be from the file's `mass_kg`, kg: the table's rounding.
pub const MASS_TOLERANCE_KG: f32 = 0.05;

fn finite(v: &[f32]) -> bool {
    v.iter().all(|x| x.is_finite())
}

impl Skeleton {
    /// The skeleton from the parsed file; every error names the segment or joint and the field.
    pub fn new(f: &File) -> Result<Skeleton, String> {
        let mut segments: Vec<Segment> = Vec::with_capacity(f.segment.len());
        for (i, r) in f.segment.iter().enumerate() {
            let at = |field: &str, why: &str| format!("character.toml: segment `{}`: {field} {why}", r.name);
            if r.name.is_empty() || segments.iter().any(|s| s.name == r.name) {
                return Err(at("name", "is empty or repeated"));
            }
            let parent = if r.parent.is_empty() {
                if i != 0 {
                    return Err(at("parent", "is empty, and only the first segment is the root"));
                }
                None
            } else {
                Some(segments.iter().position(|s| s.name == r.parent).ok_or_else(|| at("parent", "names no earlier segment"))?)
            };
            if i == 0 && parent.is_some() {
                return Err(at("parent", "must be empty: the first segment is the root"));
            }
            let checks = [
                ("attach", finite(&[r.attach]) && (0.0..=1.0).contains(&r.attach), "must be within 0 to 1"),
                ("rest_deg", finite(&[r.rest_deg]), "must be finite"),
                ("length_m", finite(&[r.length_m]) && r.length_m > 0.0, "must be above zero"),
                ("mass_kg", finite(&[r.mass_kg]) && r.mass_kg > 0.0, "must be above zero"),
                ("com", finite(&[r.com]) && (0.0..=1.0).contains(&r.com), "must be within 0 to 1"),
                ("radius_m", finite(&r.radius_m) && r.radius_m[0] > 0.0 && r.radius_m[1] > 0.0, "must be above zero"),
                ("radius_m", (r.radius_m[0] - r.radius_m[1]).abs() < r.length_m, "differ by more than the length"),
            ];
            if let Some((field, _, why)) = checks.iter().find(|(_, ok, _)| !ok) {
                return Err(at(field, why));
            }
            let side = match r.side.as_str() {
                "centre" => Side::Centre,
                "near" => Side::Near,
                "far" => Side::Far,
                _ => return Err(at("side", "must be centre, near or far")),
            };
            segments.push(Segment {
                name: r.name.clone(),
                parent,
                attach: r.attach,
                rest_rad: r.rest_deg * DEG,
                length_m: r.length_m,
                mass_kg: r.mass_kg,
                com: r.com,
                radius_m: r.radius_m,
                side,
                terminal: true,
            });
        }
        if segments.is_empty() {
            return Err("character.toml: segment: no segments".into());
        }
        for i in 0..segments.len() {
            if let Some(p) = segments[i].parent {
                segments[p].terminal = false;
            }
        }
        let mut joints: Vec<Option<Joint>> = vec![None; segments.len()];
        for j in &f.joint {
            let at = |field: &str, why: &str| format!("character.toml: joint `{}` of `{}`: {field} {why}", j.name, j.child);
            let i = segments.iter().position(|s| s.name == j.child).ok_or_else(|| at("child", "names no segment"))?;
            if segments[i].parent.is_none() || joints[i].is_some() {
                return Err(at("child", "is the root or has a joint already"));
            }
            if !(finite(&[j.min_deg, j.max_deg]) && j.min_deg < j.max_deg) {
                return Err(at("min_deg", "must be finite and below max_deg"));
            }
            if j.flex != 1.0 && j.flex != -1.0 {
                return Err(at("flex", "must be 1 or -1"));
            }
            if !(j.torque_n_m.is_finite() && j.torque_n_m >= 0.0) {
                return Err(at("torque_n_m", "must be finite and not negative"));
            }
            joints[i] = Some(Joint { name: j.name.clone(), min_rad: j.min_deg * DEG, max_rad: j.max_deg * DEG, flex: j.flex, torque_n_m: j.torque_n_m });
        }
        if let Some(s) = segments.iter().zip(&joints).find(|(s, j)| s.parent.is_some() && j.is_none()) {
            return Err(format!("character.toml: segment `{}`: joint: none given", s.0.name));
        }
        let sk = Skeleton { height_m: f.height_m, segments, joints };
        if !(f.mass_kg.is_finite() && (sk.mass_kg() - f.mass_kg).abs() <= MASS_TOLERANCE_KG) {
            return Err(format!("character.toml: mass_kg: {} but the segments sum to {}", f.mass_kg, sk.mass_kg()));
        }
        if sk.index(&f.eye.segment).is_none() {
            return Err("character.toml: eye: segment names no segment".into());
        }
        Ok(sk)
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.segments.iter().position(|s| s.name == name)
    }

    pub fn mass_kg(&self) -> f32 {
        self.segments.iter().map(|s| s.mass_kg).sum()
    }

    /// Forward kinematics: the root's proximal end at `root`, each segment turned by its joint angle in `flex` (the
    /// root's entry turns the whole body; a missing entry is 0).
    pub fn pose(&self, root: [f32; 2], flex: &[f32]) -> Vec<Pose2> {
        let mut out: Vec<Pose2> = Vec::with_capacity(self.segments.len());
        for (i, s) in self.segments.iter().enumerate() {
            let q = flex.get(i).copied().unwrap_or(0.0);
            let sign = self.joints[i].as_ref().map_or(1.0, |j| j.flex);
            let p = match s.parent {
                None => Pose2 { x: root[0], y: root[1], a: s.rest_rad + q },
                Some(p) => {
                    let parent = out[p];
                    let [x, y] = parent.along(s.attach * self.segments[p].length_m);
                    Pose2 { x, y, a: parent.a + s.rest_rad + sign * q }
                }
            };
            out.push(p);
        }
        out
    }

    /// Each joint angle held within its limits.
    pub fn clamp(&self, flex: &mut [f32]) {
        for (q, j) in flex.iter_mut().zip(&self.joints) {
            if let Some(j) = j {
                *q = q.clamp(j.min_rad, j.max_rad);
            }
        }
    }

    /// Segment `i`'s two circles as placed: centres and radii. A terminal segment's distal circle is inset by its
    /// radius, so its tip is the bone's end.
    pub fn circles(&self, i: usize, p: &Pose2) -> ([f32; 2], f32, [f32; 2], f32) {
        let s = &self.segments[i];
        let [r0, r1] = s.radius_m;
        let end = if s.terminal { s.length_m - r1 } else { s.length_m };
        ([p.x, p.y], r0, p.along(end), r1)
    }

    /// The lowest point of the body's circles.
    pub fn lowest(&self, poses: &[Pose2]) -> f32 {
        (0..self.segments.len().min(poses.len()))
            .map(|i| {
                let (a, r0, b, r1) = self.circles(i, &poses[i]);
                (a[1] - r0).min(b[1] - r1)
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// The zero pose standing on y = 0 at x = 0.
    pub fn standing(&self) -> Vec<Pose2> {
        let at_zero = self.pose([0.0, 0.0], &[]);
        self.pose([0.0, -self.lowest(&at_zero)], &[])
    }

    /// The centre of mass of a pose.
    pub fn com(&self, poses: &[Pose2]) -> [f32; 2] {
        let (mut mx, mut my, mut m) = (0.0, 0.0, 0.0);
        for (s, p) in self.segments.iter().zip(poses) {
            let [x, y] = p.along(s.com * s.length_m);
            mx += s.mass_kg * x;
            my += s.mass_kg * y;
            m += s.mass_kg;
        }
        if m > 0.0 { [mx / m, my / m] } else { [0.0, 0.0] }
    }
}

/// A pose turned to face -x about the vertical through `about_x`.
pub fn mirror(poses: &[Pose2], about_x: f32) -> Vec<Pose2> {
    poses.iter().map(|p| Pose2 { x: 2.0 * about_x - p.x, y: p.y, a: core::f32::consts::PI - p.a }).collect()
}
