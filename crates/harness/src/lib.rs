//! The headless harness: scenes built from commands, measures recorded every tick, bands judged against physical
//! laws, contact sheets, films and the report (brief 9). The scenes and what a shell starts from live in jp-scene;
//! they are re-exported here under their old paths.

pub mod bands;
pub mod case;
#[cfg(feature = "gpu-view")]
pub mod flatlook;
pub mod measures;
pub mod media;
pub mod report;
pub mod run;
pub mod stripes;
#[cfg(feature = "gpu-view")]
pub use jp_scene::{bodies, look};
pub use jp_scene::{flats, metrics, scenes, twin};
