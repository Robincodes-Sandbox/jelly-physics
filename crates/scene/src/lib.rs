//! What a shell starts a world from: the scenes, the twin setups, the flats, the metrics row and, with the `gpu`
//! feature, the GPU view's colours and the body coupling. The harness judges these; the shells run them.

#[cfg(feature = "gpu")]
pub mod bodies;
pub mod flats;
pub mod layout;
#[cfg(feature = "gpu")]
pub mod look;
pub mod metrics;
pub mod scenes;
pub mod start;
pub mod twin;
