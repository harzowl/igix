//! Synthetic data-root fixtures for static world assembly tests.

#![allow(dead_code)]

pub mod corpus_checks;
pub mod data;
mod lighting;
pub mod mission;

pub use mission::default_mission;

pub fn approx(left: f32, right: f32) -> bool {
    (left - right).abs() < 1.0e-3
}

pub fn approx_position(position: igix_core::RenderPosition, expected: (f32, f32, f32)) -> bool {
    approx(position.x, expected.0)
        && approx(position.y, expected.1)
        && approx(position.z, expected.2)
}

pub fn write_default_case() -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    igix_mission::MissionData,
) {
    let (temp, root) = data::write_case(&data::default_files());

    (temp, root, default_mission())
}
