//! Machines (pixel-game-4#272, ADR 0113): the hosts of data/machines.toml, read into jp-bodies' `MachineSpec`, which
//! builds and drives them from the parts the tank is made of (crates/bodies/src/machine.rs).

use jp_base::dmath::DEG;
use jp_bodies::{ArmSpec, DriveSpec, Form, JointKind, JointSpec, MachineSpec, PartSpec, Servo, Shape};
use serde::Deserialize;
use std::sync::OnceLock;

pub const MACHINES_TOML: &str = include_str!("../../../data/machines.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    machine: Vec<Machine>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Machine {
    kind: String,
    depth_m: f64,
    drive: Drive,
    part: Vec<Part>,
    joint: Vec<Joint>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Drive {
    power_w: f64,
    driveline_eff: f64,
    governed_km_h: f64,
    reverse_km_h: f64,
    max_tractive: f64,
    rolling: f64,
    brake: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    name: String,
    mass_kg: f64,
    friction: f32,
    shapes: Vec<RawShape>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawShape {
    #[serde(default)]
    rect: Option<[f32; 4]>,
    #[serde(default)]
    disc: Option<[f32; 3]>,
    #[serde(default)]
    poly: Option<Vec<[f32; 2]>>,
    material: String,
    #[serde(default = "yes")]
    solid: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Joint {
    a: String,
    b: String,
    at: [f32; 2],
    #[serde(default)]
    wheel: bool,
    #[serde(default)]
    arm: Option<Arm>,
    #[serde(default)]
    weld: Option<RawWeld>,
    #[serde(default)]
    tilt: Option<RawTilt>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Arm {
    min_deg: f32,
    max_deg: f32,
    rate_deg_s: f32,
    servo_hz: f64,
    damping_ratio: f64,
    max_torque_nm: f64,
    reach_m: f32,
}

/// A tilted part (pixel-game-4#301): an arm's servo, no reach, on pins of a weld's strength.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTilt {
    min_deg: f32,
    max_deg: f32,
    rate_deg_s: f32,
    servo_hz: f64,
    damping_ratio: f64,
    max_torque_nm: f64,
    strength_n: f64,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeld {
    strength_n: f64,
}

/// Checks the machines of `text`: each part has a drawing and a mass, each joint names two parts and is one kind, a
/// machine has at most one arm, and every figure is finite and in range. Returns how many there are.
pub fn check(text: &str) -> Result<usize, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("machines.toml: {e}"))?;
    for m in &f.machine {
        spec(m, "")?;
    }
    Ok(f.machine.len())
}

fn spec(m: &Machine, kind: &'static str) -> Result<MachineSpec, String> {
    let bad = |what: String| Err(format!("machines.toml: {}: {what}", m.kind));
    let pos = |x: f64| x.is_finite() && x > 0.0;
    let d = m.drive;
    if !pos(m.depth_m)
        || ![d.power_w, d.driveline_eff, d.governed_km_h, d.reverse_km_h, d.max_tractive, d.brake].into_iter().all(pos)
        || !(0.0..1.0).contains(&d.rolling)
    {
        return bad("a drive figure or the depth out of range".into());
    }
    let mut parts = Vec::new();
    for p in &m.part {
        if !pos(p.mass_kg) || !(p.friction.is_finite() && p.friction >= 0.0) || p.shapes.is_empty() {
            return bad(format!("part {} has no mass, friction or drawing", p.name));
        }
        let mut shapes = Vec::new();
        for s in &p.shapes {
            let form = match (s.rect, s.disc, &s.poly) {
                (Some(r), None, None) if r[2] > r[0] && r[3] > r[1] => Form::Rect(r),
                (None, Some(c), None) if c[2] > 0.0 => Form::Disc(c),
                (None, None, Some(c)) if c.len() >= 3 => Form::Poly(c.clone()),
                _ => return bad(format!("part {} has a shape that is not one rect, disc or poly", p.name)),
            };
            shapes.push(Shape { form, material: s.material.clone(), solid: s.solid });
        }
        parts.push(PartSpec { name: p.name.clone(), mass_kg: p.mass_kg, friction: p.friction, shapes });
    }
    let mut joints = Vec::new();
    for j in &m.joint {
        if !m.part.iter().any(|p| p.name == j.a) || !m.part.iter().any(|p| p.name == j.b) || j.a == j.b {
            return bad(format!("joint {} to {} names no part", j.a, j.b));
        }
        let servo = |min: f32, max: f32, rate: f32, hz: f64, zeta: f64, nm: f64| min < max && rate > 0.0 && pos(hz) && pos(zeta) && pos(nm);
        let kind = match (j.wheel, j.arm, j.weld, j.tilt) {
            (true, None, None, None) => JointKind::Wheel,
            (false, None, None, Some(t)) if servo(t.min_deg, t.max_deg, t.rate_deg_s, t.servo_hz, t.damping_ratio, t.max_torque_nm) && pos(t.strength_n) => {
                JointKind::Tilt {
                    arm: ArmSpec {
                        min_rad: t.min_deg * DEG,
                        max_rad: t.max_deg * DEG,
                        rate_rad_s: t.rate_deg_s * DEG,
                        servo: Servo { hz: t.servo_hz, damping_ratio: t.damping_ratio },
                        max_torque_nm: t.max_torque_nm,
                        reach_m: 0.0,
                    },
                    strength_n: t.strength_n,
                }
            }
            (false, Some(a), None, None) if servo(a.min_deg, a.max_deg, a.rate_deg_s, a.servo_hz, a.damping_ratio, a.max_torque_nm) => {
                JointKind::Arm(ArmSpec {
                    min_rad: a.min_deg * DEG,
                    max_rad: a.max_deg * DEG,
                    rate_rad_s: a.rate_deg_s * DEG,
                    servo: Servo { hz: a.servo_hz, damping_ratio: a.damping_ratio },
                    max_torque_nm: a.max_torque_nm,
                    reach_m: a.reach_m,
                })
            }
            (false, None, Some(w), None) if pos(w.strength_n) => JointKind::Weld { strength_n: w.strength_n },
            _ => return bad(format!("joint {} to {} is not one wheel, arm, weld or tilt in range", j.a, j.b)),
        };
        joints.push(JointSpec { a: j.a.clone(), b: j.b.clone(), at: j.at, kind });
    }
    if joints.iter().filter(|j| matches!(j.kind, JointKind::Arm(_))).count() > 1 {
        return bad("more than one arm".into());
    }
    if joints.iter().filter(|j| matches!(j.kind, JointKind::Tilt { .. })).count() > 1 {
        return bad("more than one tilt".into());
    }
    let drive = DriveSpec {
        power_w: d.power_w,
        driveline_eff: d.driveline_eff,
        governed_m_s: d.governed_km_h / 3.6,
        reverse_m_s: d.reverse_km_h / 3.6,
        max_tractive: d.max_tractive,
        rolling: d.rolling,
        brake: d.brake,
    };
    Ok(MachineSpec { kind, depth_m: m.depth_m, parts, joints, drive, k: 1.0 })
}

/// The machines of data/machines.toml, read once; an error names what is wrong in it.
fn all() -> &'static Result<Vec<MachineSpec>, String> {
    static ALL: OnceLock<Result<Vec<MachineSpec>, String>> = OnceLock::new();
    static FILE: OnceLock<Result<File, String>> = OnceLock::new();
    ALL.get_or_init(|| {
        let f = FILE.get_or_init(|| toml::from_str(MACHINES_TOML).map_err(|e| format!("machines.toml: {e}")));
        let f = f.as_ref().map_err(Clone::clone)?;
        f.machine.iter().map(|m| spec(m, m.kind.as_str())).collect()
    })
}

/// The machine of `kind` from data/machines.toml, at the drawing's scale (ADR 0107), or why there is none.
pub fn machine(kind: &str) -> Result<MachineSpec, String> {
    let all = all().as_ref().map_err(Clone::clone)?;
    all.iter().find(|m| m.kind == kind).cloned().ok_or(format!("machines.toml: no machine {kind}"))
}

/// The kinds data/machines.toml has, in its order.
pub fn kinds() -> Vec<&'static str> {
    all().as_ref().map(|a| a.iter().map(|m| m.kind).collect()).unwrap_or_default()
}

#[cfg(test)]
#[path = "machines_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "machines_tilt_tests.rs"]
mod tilt_tests;
