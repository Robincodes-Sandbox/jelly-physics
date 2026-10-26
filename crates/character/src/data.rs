//! `data/character.toml` as written: the rows serde reads, before the skeleton checks them.

use serde::Deserialize;

pub const CHARACTER_TOML: &str = include_str!("../../../data/character.toml");

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentRow {
    pub name: String,
    pub parent: String,
    pub attach: f32,
    pub rest_deg: f32,
    pub length_m: f32,
    pub mass_kg: f32,
    pub com: f32,
    pub radius_m: [f32; 2],
    pub side: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointRow {
    pub child: String,
    pub name: String,
    pub min_deg: f32,
    pub max_deg: f32,
    pub flex: f32,
    pub torque_n_m: f32,
}

/// The eye's pixel in its segment's frame.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eye {
    pub segment: String,
    pub along_m: f32,
    pub forward_m: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Silhouette {
    /// k of the polynomial smooth minimum, m.
    pub blend_m: f32,
    /// The pixel step towards the light, in the world.
    pub light: [i32; 2],
}

/// One state's muscle tone (ADR 0065).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tone {
    pub w_rad_s: f32,
    pub zeta: f32,
    pub root_n: [f32; 2],
    pub assist_n_m: f32,
    pub w_from_rad_s: Option<f32>,
    pub ramp_s: Option<f32>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tones {
    pub stand: Tone,
    pub aim: Tone,
    pub stumble: Tone,
    pub fall: Tone,
    pub down: Tone,
    pub getup: Tone,
    pub dead: Tone,
}

/// The active ragdoll's surface and root spring (ADR 0065 layer 4, ADR 0071).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigParams {
    pub friction: f32,
    pub restitution: f32,
    pub root_w_rad_s: f32,
    pub root_zeta: f32,
    pub assist_kp_n_m_rad: f32,
    pub assist_kd_n_m_s_rad: f32,
}

/// The controller's constants (ADR 0065 layer 1), SI.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControllerParams {
    pub width_m: f32,
    pub height_m: f32,
    pub crouch_height_m: f32,
    pub step_m: f32,
    pub walk_m_s: f32,
    pub run_m_s: f32,
    pub crouch_m_s: f32,
    pub drive_n: f32,
    pub drive_tau_s: f32,
    pub leg_n: f32,
    pub push_s: f32,
    pub coyote_s: f32,
    pub buffer_s: f32,
    pub slope_window_m: f32,
}

/// One row of the sole's traction table.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoleRow {
    pub material: String,
    pub mu: f32,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub height_m: f32,
    pub mass_kg: f32,
    pub source: String,
    pub segment: Vec<SegmentRow>,
    pub joint: Vec<JointRow>,
    pub eye: Eye,
    pub silhouette: Silhouette,
    pub tone: Tones,
    pub rig: RigParams,
    pub controller: ControllerParams,
    pub sole: Vec<SoleRow>,
}

impl Tone {
    fn check(&self, name: &str) -> Result<(), String> {
        let ok = [self.w_rad_s, self.zeta, self.root_n[0], self.root_n[1], self.assist_n_m].iter().all(|v| v.is_finite() && *v >= 0.0)
            && [self.w_from_rad_s, self.ramp_s].iter().flatten().all(|v| v.is_finite() && *v >= 0.0);
        if ok { Ok(()) } else { Err(format!("character.toml: tone.{name}: a value is negative or not finite")) }
    }
}

impl ControllerParams {
    fn check(&self) -> Result<(), String> {
        let named = [
            ("width_m", self.width_m),
            ("height_m", self.height_m),
            ("crouch_height_m", self.crouch_height_m),
            ("step_m", self.step_m),
            ("walk_m_s", self.walk_m_s),
            ("run_m_s", self.run_m_s),
            ("crouch_m_s", self.crouch_m_s),
            ("drive_n", self.drive_n),
            ("drive_tau_s", self.drive_tau_s),
            ("leg_n", self.leg_n),
            ("push_s", self.push_s),
            ("coyote_s", self.coyote_s),
            ("buffer_s", self.buffer_s),
            ("slope_window_m", self.slope_window_m),
        ];
        if let Some((k, _)) = named.iter().find(|(_, v)| !(v.is_finite() && *v > 0.0)) {
            return Err(format!("character.toml: controller.{k} must be finite and above zero"));
        }
        if self.crouch_height_m > self.height_m {
            return Err("character.toml: controller.crouch_height_m is above height_m".into());
        }
        Ok(())
    }
}

/// The file parsed and its non-skeleton tables checked; the skeleton's own checks are [`crate::Skeleton::new`].
pub fn parse(text: &str) -> Result<File, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("character.toml: {e}"))?;
    let t = &f.tone;
    for (name, tone) in [("stand", t.stand), ("aim", t.aim), ("stumble", t.stumble), ("fall", t.fall), ("down", t.down), ("getup", t.getup), ("dead", t.dead)] {
        tone.check(name)?;
    }
    f.controller.check()?;
    let r = &f.rig;
    if ![r.friction, r.restitution, r.root_w_rad_s, r.root_zeta, r.assist_kp_n_m_rad, r.assist_kd_n_m_s_rad].iter().all(|v| v.is_finite() && *v >= 0.0) {
        return Err("character.toml: rig: a value is negative or not finite".into());
    }
    if !(f.silhouette.blend_m.is_finite() && f.silhouette.blend_m >= 0.0) {
        return Err("character.toml: silhouette.blend_m must be finite and not negative".into());
    }
    if let Some(s) = f.sole.iter().find(|s| !(s.mu.is_finite() && s.mu >= 0.0)) {
        return Err(format!("character.toml: sole `{}`: mu must be finite and not negative", s.material));
    }
    if !(f.eye.along_m.is_finite() && f.eye.forward_m.is_finite()) {
        return Err("character.toml: eye: along_m and forward_m must be finite".into());
    }
    Ok(f)
}
