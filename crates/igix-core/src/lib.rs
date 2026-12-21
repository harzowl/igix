#![deny(unsafe_code)]

//! Shared IGIX domain primitives and boundary diagnostic vocabulary.
//!
//! The crate stays standard-library-only so format, asset, mission and world
//! crates can share coordinates, mission paths and fail-closed diagnostics
//! without depending on Bevy or configuration plumbing.

mod bytes;
mod color;
mod diagnostic;
mod geometry;
mod mission_path;
mod player;
mod uv;

pub use bytes::{
    four_byte_code_matches, pack_four_byte_code, read_u16_le, read_u32_be, read_u32_le,
    reverse_four_byte_code,
};
pub use color::Rgba8;
pub use diagnostic::{BoundaryDiagnostic, DiagnosticStage};
pub use geometry::{EnginePosition, RawPosition, RenderPosition};
pub use mission_path::{MissionPath, MissionPathError};
pub use player::{
    CROUCHED_EYE_HEIGHT, HUMAN_BODY_ORIGIN_HEIGHT, HUMAN_CROUCHED_TARGET_HEIGHT,
    HUMAN_STANDING_TARGET_HEIGHT, STANDING_EYE_HEIGHT,
};
pub use uv::UvRect;

#[cfg(test)]
mod tests;
