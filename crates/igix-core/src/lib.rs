#![deny(unsafe_code)]

//! Shared IGIX domain primitives and boundary diagnostic vocabulary.
//!
//! The crate stays standard-library-only so format, asset, mission and world
//! crates can share coordinates, mission paths and fail-closed diagnostics
//! without depending on Bevy or configuration plumbing.

mod diagnostic;
mod geometry;
mod mission_path;

pub use diagnostic::{BoundaryDiagnostic, DiagnosticStage};
pub use geometry::{EnginePosition, RawPosition, RenderPosition};
pub use mission_path::{MissionPath, MissionPathError};

#[cfg(test)]
mod tests;
