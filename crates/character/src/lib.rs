//! The character (ADR 0065, ADR 0069, pixel-game-4#11): one adult figure, its skeleton and tables from
//! `data/character.toml`. Metres, kilograms, seconds and radians; positions y up, the figure facing +x unless mirrored.

pub mod controller;
pub mod data;
pub mod figure;
pub mod gait;
pub mod ground;
pub mod harm;
pub mod held;
pub mod ik;
pub mod inertial;
pub mod lying;
pub mod persist;
pub mod raster;
pub mod scale;
pub mod skeleton;

pub use data::{ControllerParams, Eye, FigureParams, Palette, Silhouette, SoleRow, Tone, Tones};
pub use skeleton::{Joint, Pose2, Segment, Side, Skeleton, mirror};

/// Everything in `data/character.toml`, checked.
#[derive(Clone, Debug)]
pub struct Character {
    pub skeleton: Skeleton,
    pub eye: Eye,
    pub silhouette: Silhouette,
    pub tone: Tones,
    pub controller: ControllerParams,
    pub sole: Vec<SoleRow>,
    pub figure: FigureParams,
}

impl Character {
    pub fn parse(text: &str) -> Result<Character, String> {
        let f = data::parse(text)?;
        let skeleton = Skeleton::new(&f)?;
        Ok(Character { skeleton, eye: f.eye, silhouette: f.silhouette, tone: f.tone, controller: f.controller, sole: f.sole, figure: f.figure })
    }

    /// The figure as committed.
    pub fn builtin() -> Result<Character, String> {
        Character::parse(data::CHARACTER_TOML)
    }
}
