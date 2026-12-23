//! Structured failure tests for schema, task and terrain validation.

use igix_qvm::RecordedCall;

use crate::{MissionData, MissionErrorKind};

use super::{
    call, declaration_call, expect_kind, float, ident, int, manifest_call, material_call, string,
    task_call, tile_map_call, unit, valid_building_fields,
};

#[test]
fn manifest_requires_one_valid_define_mission_record() {
    assert_eq!(
        MissionData::extract(&[]).expect_err("missing").kind(),
        MissionErrorKind::MissingMissionDefinition
    );
    expect_kind(
        &[manifest_call(), manifest_call()],
        MissionErrorKind::DuplicateMissionDefinition,
    );

    let short = call("DefineMission", vec![int(1)]);

    expect_kind(&[short], MissionErrorKind::MalformedCallback);
}

#[test]
fn manifest_field_types_and_paths_are_validated() {
    let mut wrong_path = manifest_call();

    wrong_path.arguments[5] = int(9);
    expect_kind(&[wrong_path], MissionErrorKind::InvalidValue);

    let mut empty_level = manifest_call();

    empty_level.arguments[5] = string("");
    expect_kind(&[empty_level], MissionErrorKind::InvalidValue);

    let mut wrong_id = manifest_call();

    wrong_id.arguments[0] = float(1.0);
    expect_kind(&[wrong_id], MissionErrorKind::InvalidValue);

    let mut unknown_next = manifest_call();

    unknown_next.arguments[4] = ident("MISSION_NEXT_UNKNOWN");
    expect_kind(&[unknown_next], MissionErrorKind::InvalidValue);
}

#[test]
fn declarations_must_match_explicit_schema_prefixes() {
    let mut fields = valid_building_fields();

    fields[0] = ("PositionX", "ObjectPos");

    let calls = vec![manifest_call(), declaration_call(&fields)];

    expect_kind(&calls, MissionErrorKind::SchemaDrift);

    let mut fields = valid_building_fields();

    fields[1] = ("Orientation", "Real32");

    let calls = vec![manifest_call(), declaration_call(&fields)];

    expect_kind(&calls, MissionErrorKind::SchemaDrift);

    let malformed = call(
        "Task_DeclareParameters",
        vec![string("Building"), string("Position")],
    );

    expect_kind(
        &[manifest_call(), malformed],
        MissionErrorKind::InvalidDeclaration,
    );
}

/// Builds a `TextureModifier` task call with an out-of-range texture level.
fn texture_modifier_with_invalid_level_call() -> RecordedCall {
    task_call(
        "TextureModifier",
        7,
        vec![
            float(0.0),
            float(0.0),
            float(0.0),
            float(8.0),
            int(1),
            int(2),
            int(128),
            ident("FALSE"),
        ],
    )
}

#[test]
fn task_ids_headers_and_required_fields_fail_closed() {
    let valid_fields = vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        string("model"),
    ];
    let duplicate = vec![
        manifest_call(),
        task_call("Building", 5, valid_fields.clone()),
        task_call("Building", 5, valid_fields),
    ];

    expect_kind(&duplicate, MissionErrorKind::DuplicateTaskId);

    let short = call("Task_New", vec![int(1), string("Building")]);

    expect_kind(
        &[manifest_call(), short],
        MissionErrorKind::InvalidTaskRecord,
    );

    let wrong_type = task_call("Building", 5, vec![unit(); 7]);

    expect_kind(
        &[manifest_call(), wrong_type],
        MissionErrorKind::InvalidValue,
    );

    let missing = task_call("Building", 5, vec![float(0.0); 6]);

    expect_kind(
        &[manifest_call(), missing],
        MissionErrorKind::MalformedCallback,
    );

    let wrong_level = texture_modifier_with_invalid_level_call();

    expect_kind(
        &[manifest_call(), wrong_level],
        MissionErrorKind::InvalidValue,
    );
}

/// Builds a terrain material call whose tile value exceeds the valid range.
fn material_with_invalid_tile_call() -> RecordedCall {
    let mut bad_material_tile = material_call(0);

    bad_material_tile.arguments[2 + 4] = int(64);

    bad_material_tile
}

#[test]
fn terrain_callbacks_validate_counts_ranges_and_duplicates() {
    expect_kind(
        &[manifest_call(), call("CreateTerrainTileMap", vec![int(0)])],
        MissionErrorKind::MalformedCallback,
    );
    expect_kind(
        &[manifest_call(), call("CreateTerrainMaterial", vec![int(0)])],
        MissionErrorKind::MalformedCallback,
    );
    expect_kind(
        &[manifest_call(), tile_map_call(64)],
        MissionErrorKind::OutOfRange,
    );
    expect_kind(
        &[manifest_call(), material_call(32)],
        MissionErrorKind::OutOfRange,
    );

    let mut bad_tile = tile_map_call(0);

    bad_tile.arguments[1] = int(256);
    expect_kind(&[manifest_call(), bad_tile], MissionErrorKind::OutOfRange);

    let bad_material_tile = material_with_invalid_tile_call();

    expect_kind(
        &[manifest_call(), bad_material_tile],
        MissionErrorKind::OutOfRange,
    );

    expect_kind(
        &[
            manifest_call(),
            tile_map_call(0),
            tile_map_call(1),
            tile_map_call(0),
        ],
        MissionErrorKind::DuplicateTableIndex,
    );
    expect_kind(
        &[
            manifest_call(),
            material_call(0),
            material_call(1),
            material_call(0),
        ],
        MissionErrorKind::DuplicateTableIndex,
    );
}

#[test]
fn terrain_material_rejects_out_of_range_stored_field() {
    let mut bad_stored_material = material_call(0);

    bad_stored_material.arguments[1] = int(256);
    expect_kind(
        &[manifest_call(), bad_stored_material],
        MissionErrorKind::OutOfRange,
    );
}
