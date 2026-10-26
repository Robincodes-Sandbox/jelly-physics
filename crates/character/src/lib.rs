//! The character (ADR 0065, ADR 0069, pixel-game-4#11): one adult figure, its skeleton and tables from
//! `data/character.toml`. Metres, kilograms, seconds and radians; positions y up, the figure facing +x unless mirrored.

pub mod controller;
pub mod data;
pub mod ground;
pub mod ik;
pub mod inertial;
pub mod raster;
pub mod rig;
pub mod skeleton;
pub mod tone;

pub use data::{ControllerParams, Eye, RigParams, Silhouette, SoleRow, Tone, Tones};
pub use skeleton::{Joint, Pose2, Segment, Side, Skeleton, mirror};

/// Everything in `data/character.toml`, checked.
#[derive(Clone, Debug)]
pub struct Character {
    pub skeleton: Skeleton,
    pub eye: Eye,
    pub silhouette: Silhouette,
    pub tone: Tones,
    pub rig: RigParams,
    pub controller: ControllerParams,
    pub sole: Vec<SoleRow>,
}

impl Character {
    pub fn parse(text: &str) -> Result<Character, String> {
        let f = data::parse(text)?;
        let skeleton = Skeleton::new(&f)?;
        Ok(Character { skeleton, eye: f.eye, silhouette: f.silhouette, tone: f.tone, rig: f.rig, controller: f.controller, sole: f.sole })
    }

    /// The figure as committed.
    pub fn builtin() -> Result<Character, String> {
        Character::parse(data::CHARACTER_TOML)
    }
}
