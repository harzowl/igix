//! Positive typed extraction tests across manifest, tasks and terrain tables.

use igix_qvm::{RecordedCall, Value};

use crate::{ColorRgb, ObjectPosition, OrientationAngles};

use super::{
    declaration_call, extract_with, float, ident, int, material_call, string, task_call,
    tile_map_call, unit, valid_building_fields,
};

fn light_category(ambient: f32, fog: f32, density: f32, link: i32) -> Vec<Value> {
    vec![
        float(ambient),
        float(ambient),
        float(ambient),
        float(fog),
        float(fog),
        float(fog),
        float(density),
        int(link),
    ]
}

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

    assert_eq!(data.manifest.mission_id, 1);
    assert_eq!(data.manifest.name_key, "Mission 1 Name");
    assert_eq!(data.manifest.description_key, "Mission 1 Desc");
    assert_eq!(data.manifest.next_mission_id, 2);
    assert_eq!(
        data.manifest.level_resource_path,
        "missions/location0/level1"
    );
    assert_eq!(
        data.manifest.common_resource_path,
        "missions/location0/common"
    );
    assert_eq!(data.manifest.picture_resource, "mission1.spr");
    assert_eq!(data.manifest.pending_field_empty_string, string(""));
    assert_eq!(data.declarations.len(), 1);
    assert_eq!(data.raw_tasks.len(), 2);
    assert_eq!(data.raw_tasks[1].type_name, "MysteryTask");
    assert_eq!(data.raw_tasks[1].arguments.len(), 5);
    assert_eq!(data.raw_tasks[1].arguments[3], string("kept"));
}

#[test]
fn unknown_task_types_and_trailing_arguments_remain_non_fatal() {
    let unknown = task_call(
        "HumanSoldier",
        91,
        vec![string("raw"), int(4), unit(), unit()],
    );
    let mut player = player_call();

    player.arguments.extend([unit(), unit()]);

    let data = extract_with(vec![unknown, player]).expect("non-fatal extraction");

    assert_eq!(data.raw_tasks.len(), 2);
    assert_eq!(data.raw_tasks[0].type_name, "HumanSoldier");
    assert_eq!(data.raw_tasks[0].arguments[3], string("raw"));
    assert_eq!(data.raw_tasks[0].arguments.last(), Some(&unit()));
    assert_eq!(data.human_players.len(), 1);
    assert_eq!(data.raw_tasks[1].arguments.last(), Some(&unit()));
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

    assert_eq!(data.buildings.len(), 1);
    assert_eq!(
        data.buildings[0].position,
        ObjectPosition {
            x: 24316832.0,
            y: -55962090.0,
            z: 174413140.0,
        }
    );
    assert_eq!(
        data.buildings[0].orientation,
        OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: 0.0,
        }
    );
    assert_eq!(data.buildings[0].model, "438_01_1");
    assert_eq!(data.rigid_objects.len(), 1);
    assert_eq!(
        data.rigid_objects[0].dirlight_angular_effect,
        ColorRgb {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
        }
    );
    assert_eq!(data.doors.len(), 1);
    assert!(!data.doors[0].pickable);
    assert_eq!(data.doors[0].model, "500_01_1");
    assert_eq!(data.human_players.len(), 1);
    assert_eq!(data.human_players[0].gamma, 3.095987);
    assert_eq!(data.raw_tasks[3].arguments.len(), 10);
    assert!(data.raw_tasks[3].arguments.last() == Some(&unit()));
}

#[test]
fn extracts_sky_tasks_with_trailing_raw_units() {
    let mut sky_fields = vec![
        float(0.941667),
        float(4.0),
        float(100.0),
        float(0.2),
        float(0.288462),
        float(0.4),
        ident("TRUE"),
        float(15.0),
    ];

    sky_fields.extend((0..15).map(|index| float(index as f32 * 0.01)));

    let mut sky = task_call("FlatSky", -1, sky_fields);

    sky.arguments.push(unit());
    sky.arguments.push(unit());

    let layer = task_call(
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
    );
    let data = extract_with(vec![sky, layer]).expect("sky extraction");

    assert_eq!(data.flat_skies.len(), 1);
    assert_eq!(data.flat_skies[0].fog_amount, 0.941667);
    assert!(data.flat_skies[0].snap_colours);
    assert_eq!(data.flat_sky_layers.len(), 1);
    assert_eq!(
        data.flat_sky_layers[0].texture_file_name,
        "missions/location0/common/textures/sky_layer1.tex"
    );
    assert_eq!(data.flat_sky_layers[0].alpha, 1.0);
    assert_eq!(data.raw_tasks[0].arguments.len(), 28);
}

#[test]
fn extracts_modifier_heightmap_and_terrain_lightmap_tasks() {
    let modifier = task_call(
        "TextureModifier",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(8),
            int(1),
            int(2),
            int(128),
            ident("FALSE"),
        ],
    );
    let height = task_call(
        "HeightMap",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(11),
            int(128),
            ident("FALSE"),
            int(0),
            int(8),
            int(7),
        ],
    );
    let lightmap = task_call(
        "TerrainLightMap",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(10),
            int(64),
            int(254),
            ident("TRUE"),
        ],
    );
    let data = extract_with(vec![modifier, height, lightmap]).expect("terrain task extraction");

    assert_eq!(data.texture_modifiers.len(), 1);
    assert_eq!(data.texture_modifiers[0].material_index, 1);
    assert!(!data.texture_modifiers[0].is_edit);
    assert_eq!(data.height_maps.len(), 1);
    assert_eq!(data.height_maps[0].normal_smooth, 8);
    assert_eq!(data.terrain_light_maps.len(), 1);
    assert_eq!(data.terrain_light_maps[0].texture_index, 254);
    assert!(data.terrain_light_maps[0].generated_when_created);
}

fn light_calls() -> Vec<RecordedCall> {
    let global = task_call(
        "GlobalLight",
        4,
        vec![
            float(36.5),
            int(0),
            int(0),
            int(0),
            float(0.95),
            float(0.95),
            float(0.95),
            float(0.675),
            unit(),
            unit(),
        ],
    );
    let dir = task_call(
        "Dirlight",
        5,
        vec![ident("TRUE"), ident("TRUE"), float(18.0), unit(), unit()],
    );

    vec![global, dir]
}

#[test]
fn extracts_global_and_directional_light_records() {
    let data = extract_with(light_calls()).expect("light extraction");

    assert_eq!(data.global_lights.len(), 1);
    assert_eq!(data.global_lights[0].radiosity_intensity, 36.5);
    assert_eq!(data.dir_lights.len(), 1);
    assert!(data.dir_lights[0].affects_terrain);
    assert_eq!(data.raw_tasks[0].arguments.len(), 13);
}

fn global_light_keyframe_call() -> RecordedCall {
    let mut fields = vec![ident("FALSE")];

    fields.extend(light_category(0.2, 0.3, 1.5, -1));
    fields.extend(light_category(0.4, 0.5, 1.6, 0));
    fields.extend(light_category(0.6, 0.7, 1.7, 1));
    fields.extend(light_category(0.8, 0.9, 1.8, 2));
    fields.extend(light_category(1.0, 1.1, 1.9, 3));
    fields.extend([
        float(0.1),
        float(0.2),
        float(0.3),
        float(0.4),
        float(0.5),
        float(0.6),
        float(0.7),
        float(0.8),
        float(0.9),
        float(12.0),
    ]);

    task_call("GlobalLightKeyframe", -1, fields)
}

#[test]
fn extracts_global_light_keyframe_records() {
    let data =
        extract_with(vec![global_light_keyframe_call()]).expect("global keyframe extraction");

    assert_eq!(data.global_light_keyframes.len(), 1);
    assert_eq!(data.global_light_keyframes[0].terrain.fog_density, 1.5);
    assert_eq!(
        data.global_light_keyframes[0]
            .object_category_four
            .link_setting,
        3
    );
    assert_eq!(data.global_light_keyframes[0].time, 12.0);
}

#[test]
fn extracts_dirlight_keyframe_and_lightmap_info_records() {
    let dir_keyframe = task_call(
        "DirlightKeyframe",
        -1,
        vec![
            float(2.67),
            float(0.47),
            int(0),
            float(0.85),
            float(0.36),
            int(0),
            float(0.26),
            float(0.18),
            float(100.0),
        ],
    );
    let info = task_call(
        "LightmapInfo",
        -1,
        vec![
            int(1),
            int(1),
            int(450),
            int(1500),
            int(1),
            float(170.0),
            float(0.12),
            float(0.12),
            float(0.12),
            string("obj00014"),
        ],
    );
    let data = extract_with(vec![dir_keyframe, info]).expect("lightmap info extraction");

    assert_eq!(data.dir_light_keyframes.len(), 1);
    assert_eq!(data.dir_light_keyframes[0].beta, 2.67);
    assert_eq!(data.dir_light_keyframes[0].back_colour.blue, 0.18);
    assert_eq!(data.lightmap_infos.len(), 1);
    assert_eq!(data.lightmap_infos[0].filename, "obj00014");
}

#[test]
fn extracts_terrain_tile_maps_and_material_levels() {
    let data = extract_with(vec![tile_map_call(0), material_call(0)]).expect("terrain tables");

    assert_eq!(data.terrain.tile_maps.len(), 1);
    assert_eq!(data.terrain.materials.len(), 1);

    let tile_map = data.terrain.tile_map(0).expect("tile map zero");

    assert_eq!(tile_map.tiles.len(), 64);
    assert_eq!(tile_map.tiles[1], 1);

    let material = data.terrain.material(0).expect("material zero");

    assert_eq!(material.stored_field, 1);
    assert_eq!(material.levels.len(), 32);
    assert_eq!(material.levels[0].flag, 1);
    assert_eq!(material.levels[0].first_real, 2.0);
    assert_eq!(material.levels[0].scale_x, 1.0);
    assert_eq!(material.levels[0].tile_set_x, 0);
    assert_eq!(material.levels[0].scale_y, 1.0);
}
