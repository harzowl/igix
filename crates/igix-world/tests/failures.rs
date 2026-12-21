//! Synthetic failure tests for malformed extractor outputs and fixture files.

mod support;

use igix_core::{DiagnosticStage, MissionPath};
use igix_mission::{MissionData, ObjectPosition};
use igix_test_support::fixtures::FixtureFile;
use igix_test_support::{IlffArchiveEntry, build_ilff_archive};
use igix_world::WorldErrorKind;

fn build_error_kind(files: &[FixtureFile], mission: &MissionData) -> WorldErrorKind {
    let (temp, root) = support::data::write_case(files);
    let kind = support::scene(&root, mission)
        .expect_err("world assembly should fail")
        .kind();

    drop(temp);

    kind
}

fn assert_invalid_terrain(files: &[FixtureFile], mutate: impl FnOnce(&mut MissionData)) {
    let mut mission = support::default_mission();

    mutate(&mut mission);
    assert_eq!(
        build_error_kind(files, &mission),
        WorldErrorKind::InvalidTerrain
    );
}

fn build_error(files: &[FixtureFile], mission: &MissionData) -> igix_world::WorldError {
    let (temp, root) = support::data::write_case(files);
    let error = support::scene(&root, mission).expect_err("world assembly should fail");

    drop(temp);

    error
}

#[test]
fn missing_spawn_and_malformed_records_fail_as_scene_errors() {
    let files = support::data::default_files();
    let mut mission = support::default_mission();

    mission.world_state.human_players.clear();
    assert_eq!(
        build_error_kind(&files, &mission),
        WorldErrorKind::MissingContext
    );

    let mut mission = support::default_mission();

    mission.world_state.buildings[0].placement.model_name.model = "missing_model".to_owned();
    assert_eq!(
        build_error_kind(&files, &mission),
        WorldErrorKind::MissingModelMapping
    );

    let mut mission = support::default_mission();

    mission.world_state.human_players[0].position = ObjectPosition {
        x: f32::NAN,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        build_error_kind(&files, &mission),
        WorldErrorKind::InvalidScene
    );

    let mut mission = support::default_mission();

    mission.world_state.flat_skies.clear();
    assert_eq!(
        build_error_kind(&files, &mission),
        WorldErrorKind::MissingContext
    );
}

#[test]
fn terrain_table_and_modifier_mismatches_fail_closed() {
    let files = support::data::default_files();

    assert_invalid_terrain(&files, |mission| {
        mission.world_state.terrain.tile_maps[0].tiles[0] = 7;
    });
    assert_invalid_terrain(&files, |mission| {
        mission.environment_state.texture_modifiers[0].material_index = 9;
    });
    assert_invalid_terrain(&files, |mission| {
        mission.environment_state.texture_modifiers[0].size = 64;
    });
    assert_invalid_terrain(&files, |mission| {
        mission.environment_state.terrain_light_maps[0].size = 32;
    });
}

#[test]
fn unreferenced_tile_maps_do_not_reject_out_of_range_texture_indices() {
    let files = support::data::default_files();
    let mut mission = support::default_mission();
    let mut unused = mission.world_state.terrain.tile_maps[0].clone();

    unused.tile_set_index = 7;
    unused.tiles.fill(255);
    mission.world_state.terrain.tile_maps.push(unused);

    let (temp, root) = support::data::write_case(&files);
    let scene = support::scene(&root, &mission).expect("unused tile map is ignored");

    assert_eq!(scene.geometry.terrain.geometry.tile_maps.len(), 2);
    drop(temp);
}

#[test]
fn missing_height_grid_fails_when_heightmap_tasks_exist() {
    let mut files = support::data::default_files();

    support::data::remove_file(&mut files, "missions/location0/level1/terrain/terrain.hmp");

    let mission = support::default_mission();
    let error = build_error(&files, &mission);

    assert_eq!(error.kind(), WorldErrorKind::InvalidTerrain);
    assert_eq!(error.input(), "terrain/terrain.hmp");
}

fn missing_asset_kind(mission: &MissionData, path: &str) -> WorldErrorKind {
    let mut files = support::data::default_files();

    support::data::replace_file(&mut files, path, build_ilff_archive(&[]));

    build_error_kind(&files, mission)
}

fn missing_file_kind(mission: &MissionData, path: &str) -> WorldErrorKind {
    let mut files = support::data::default_files();

    support::data::remove_file(&mut files, path);

    build_error_kind(&files, mission)
}

#[test]
fn missing_archives_resources_and_textures_report_asset_failures() {
    let mission = support::default_mission();

    for path in [
        support::data::MODEL_PATH,
        support::data::TEXTURE_PATH,
        support::data::COMMON_MODEL_PATH,
        support::data::COMMON_TEXTURE_PATH,
        support::data::SKY_TEXTURE_PATH,
    ] {
        assert_eq!(
            missing_file_kind(&mission, path),
            WorldErrorKind::Asset,
            "missing {path}"
        );
    }

    assert_eq!(
        missing_asset_kind(&mission, support::data::MODEL_PATH),
        WorldErrorKind::Asset
    );
    assert_eq!(
        missing_asset_kind(&mission, support::data::TEXTURE_PATH),
        WorldErrorKind::Asset
    );
}

#[test]
fn malformed_model_terrain_and_skinned_model_fail_with_format_or_scene_kind() {
    let mission = support::default_mission();
    let mut files = support::data::default_files();
    let bad_model = build_ilff_archive(&[IlffArchiveEntry::new(
        "LOCAL:models/prop.mef",
        b"BODY",
        b"bad",
    )]);

    support::data::replace_file(&mut files, support::data::MODEL_PATH, bad_model);

    let error = build_error(&files, &mission);

    assert_eq!(error.kind(), WorldErrorKind::Format);
    assert_eq!(error.stage(), DiagnosticStage::Format);

    let mut files = support::data::default_files();
    let skinned = support::data::skinned_empty_model_bytes();
    let skinned_archive = build_ilff_archive(&[IlffArchiveEntry::new(
        "LOCAL:models/prop.mef",
        b"BODY",
        &skinned,
    )]);

    support::data::replace_file(&mut files, support::data::MODEL_PATH, skinned_archive);
    assert_eq!(
        build_error_kind(&files, &mission),
        WorldErrorKind::UnsupportedModelFormat
    );

    let mut files = support::data::default_files();

    support::data::replace_file(
        &mut files,
        "missions/location0/level1/terrain/terrain.cmd",
        vec![0; 3],
    );

    let error = build_error(&files, &mission);

    assert_eq!(error.kind(), WorldErrorKind::Format);
    assert!(error.input().ends_with("terrain.cmd"));
}

#[test]
fn load_world_reports_missing_mission_script_as_mission_failure() {
    let (temp, root) = support::data::write_case(&support::data::default_files());
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let error = support::scene_from_path(&root, &mission_path).expect_err("missing mission.qvm");

    assert_eq!(error.kind(), WorldErrorKind::Mission);
    assert_eq!(error.input(), "missions/location0/level1/mission.qvm");

    drop(temp);
}
