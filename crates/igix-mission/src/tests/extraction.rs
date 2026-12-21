//! Positive typed extraction tests across manifest, tasks and terrain tables.

use igix_qvm::RecordedCall;

use crate::{ColorRgb, ObjectPosition, OrientationAngles};

use super::{
    declaration_call, extract_with, float, ident, int, manifest_call, string, task_call, unit,
    valid_building_fields,
};

fn building_call() -> RecordedCall {
    task_call(
        "Building",
        1100,
        vec![
            float(24316832.0),
            float(-55962090.0),
            float(174413140.0),
            float(0.0),
            float(0.0),
            float(0.0),
            string("438_01_1"),
        ],
    )
}

fn rigid_call() -> RecordedCall {
    task_call(
        "EditRigidObj",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.0),
            float(0.0),
            float(1.396),
            string("319_02_1"),
            int(1),
            int(1),
            int(1),
            int(0),
            int(0),
            int(0),
        ],
    )
}

fn door_call() -> RecordedCall {
    let mut fields = vec![
        float(10.0),
        float(20.0),
        float(30.0),
        int(-1),
        int(0),
        int(0),
        int(0),
        int(0),
        float(std::f32::consts::FRAC_PI_2),
        string("500_01_1"),
        int(0),
        int(1),
        ident("FALSE"),
        float(4.0),
    ];

    fields.extend((0..6).map(|_| string("")));

    task_call("Door", -1, fields)
}

fn player_call() -> RecordedCall {
    let mut fields = vec![
        float(24578514.0),
        float(-55852816.0),
        float(174421680.0),
        float(3.095987),
        string("000_01_1"),
        int(0),
    ];

    fields.push(unit());

    task_call("HumanPlayer", 0, fields)
}

#[test]
fn extracts_manifest_declarations_and_lossless_raw_tasks() {
    let unknown = task_call("MysteryTask", -1, vec![string("kept"), float(1.5)]);
    let data = extract_with(vec![
        declaration_call(&valid_building_fields()),
        building_call(),
        unknown,
    ])
    .expect("valid extraction");

    assert_manifest_fields(&data);
    assert_eq!(data.world_state.declarations.len(), 1);
    assert_eq!(data.world_state.raw_tasks.len(), 2);
    assert_eq!(data.world_state.raw_tasks[1].type_name, "MysteryTask");
    assert_eq!(data.world_state.raw_tasks[1].arguments.len(), 5);
    assert_eq!(data.world_state.raw_tasks[1].arguments[3], string("kept"));
}

/// Asserts every confirmed manifest field extracted from the sample mission.
fn assert_manifest_fields(data: &crate::MissionData) {
    let manifest = &data.world_state.manifest;
    let details = &manifest;

    assert_eq!(details.mission_id, 1);
    assert_eq!(details.name_key, "Mission 1 Name");
    assert_eq!(details.description_key, "Mission 1 Desc");
    assert_eq!(details.next_mission_id, 2);
    assert_eq!(details.level_resource_path, "missions/location0/level1");
    assert_eq!(details.common_resource_path, "missions/location0/common");
    assert_eq!(details.picture_resource, "mission1.spr");
    assert_eq!(manifest.pending_field_empty_string, string(""));
}

#[test]
fn manifest_accepts_undefined_next_mission_sentinel() {
    let mut manifest = manifest_call();

    manifest.arguments[4] = ident("MISSION_NEXT_MISSION_UNDEFINED");

    let data = crate::MissionData::extract(&[manifest]).expect("sentinel manifest");

    assert_eq!(data.world_state.manifest.next_mission_id, -1);
}

#[test]
fn unknown_task_types_and_trailing_arguments_remain_non_fatal() {
    let unknown = task_call(
        "MysteryTask",
        91,
        vec![string("raw"), int(4), unit(), unit()],
    );
    let mut player = player_call();

    player.arguments.extend([unit(), unit()]);

    let data = extract_with(vec![unknown, player]).expect("non-fatal extraction");

    assert_eq!(data.world_state.raw_tasks.len(), 2);
    assert_eq!(data.world_state.raw_tasks[0].type_name, "MysteryTask");
    assert_eq!(data.world_state.raw_tasks[0].arguments[3], string("raw"));
    assert_eq!(
        data.world_state.raw_tasks[0].arguments.last(),
        Some(&unit())
    );
    assert_eq!(data.world_state.human_players.len(), 1);
    assert_eq!(
        data.world_state.raw_tasks[1].arguments.last(),
        Some(&unit())
    );
}

#[test]
fn extracts_static_placements_and_player_spawn() {
    let data = extract_with(vec![
        building_call(),
        rigid_call(),
        door_call(),
        player_call(),
    ])
    .expect("placement extraction");

    assert_eq!(data.world_state.buildings.len(), 1);
    assert_eq!(
        data.world_state.buildings[0].placement.position,
        ObjectPosition {
            x: 24316832.0,
            y: -55962090.0,
            z: 174413140.0,
        }
    );
    assert_eq!(
        data.world_state.buildings[0].placement.orientation,
        OrientationAngles::zero()
    );
    assert_eq!(
        data.world_state.buildings[0].placement.model_name.model,
        "438_01_1"
    );
    assert_eq!(data.world_state.rigid_objects.len(), 1);
    assert_eq!(
        data.world_state.rigid_objects[0].dirlight_angular_effect,
        ColorRgb {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
        }
    );
    assert_eq!(data.world_state.doors.len(), 1);
    assert!(!data.world_state.doors[0].state.pickable);
    assert_eq!(data.world_state.doors[0].state.model, "500_01_1");
    assert_eq!(data.world_state.human_players.len(), 1);
    assert_eq!(
        data.world_state.human_players[0].heading_model.gamma,
        3.095987
    );
    assert_eq!(data.world_state.raw_tasks[3].arguments.len(), 10);
    assert!(data.world_state.raw_tasks[3].arguments.last() == Some(&unit()));
}

/// Builds a FlatSky task call with trailing raw unit arguments.
fn sky_call() -> RecordedCall {
    let mut fields = vec![
        float(0.941667),
        float(4.0),
        float(100.0),
        float(0.2),
        float(0.288462),
        float(0.4),
        ident("TRUE"),
        float(15.0),
    ];

    fields.extend((0..15).map(|index| float(index as f32 * 0.01)));

    let mut sky = task_call("FlatSky", -1, fields);

    sky.arguments.push(unit());
    sky.arguments.push(unit());

    sky
}

/// Builds a FlatSkyLayer task call with authored texture and scrolling data.
fn sky_layer_call() -> RecordedCall {
    task_call(
        "FlatSkyLayer",
        -1,
        vec![
            string("missions/location0/common/textures/sky_layer1.tex"),
            float(0.00001),
            float(0.00031),
            float(0.00006),
            int(1),
            float(0.75),
            float(0.961538),
            float(0.980769),
        ],
    )
}

#[test]
fn extracts_sky_tasks_with_trailing_raw_units() {
    let sky = sky_call();
    let layer = sky_layer_call();
    let data = extract_with(vec![sky, layer]).expect("sky extraction");

    assert_eq!(data.world_state.flat_skies.len(), 1);
    assert_eq!(data.world_state.flat_skies[0].fog_amount, 0.941667);
    assert!(data.world_state.flat_skies[0].snap_colours);
    assert_eq!(data.environment_state.flat_sky_layers.len(), 1);
    assert_eq!(
        data.environment_state.flat_sky_layers[0].texture_file_name,
        "missions/location0/common/textures/sky_layer1.tex"
    );
    assert_eq!(data.environment_state.flat_sky_layers[0].motion.alpha, 1.0);
    assert_eq!(data.world_state.raw_tasks[0].arguments.len(), 28);
}
