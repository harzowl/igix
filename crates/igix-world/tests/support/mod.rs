//! Synthetic data-root fixtures for static world assembly tests.

#![allow(dead_code)]

pub mod corpus_checks;
pub mod data;
mod lighting;
pub mod mission;

pub use mission::default_mission;

/// Loads one retail corpus level into a static world scene.
pub fn world_scene(level_path: &str) -> igix_world::WorldScene {
    let root = igix_assets::DataRoot::open(igix_test_support::corpus_root())
        .expect("valid retail data root");
    let mission = igix_core::MissionPath::parse(level_path).expect("valid mission path");

    igix_world::WorldScene::load(&root, &mission).expect("static world assembly")
}

/// Counts placements of one kind in a scene.
pub fn placement_count(scene: &igix_world::WorldScene, kind: igix_world::PlacementKind) -> usize {
    scene
        .placements
        .iter()
        .filter(|placement| placement.kind == kind)
        .count()
}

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
