//! Lighting, keyframe and terrain-table extraction tests.

use igix_qvm::{RecordedCall, Value};

use super::{
    extract_with, float, ident, int, material_call, string, task_call, tile_map_call, unit,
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

    assert_eq!(data.environment_state.global_lights.len(), 1);
    assert_eq!(
        data.environment_state.global_lights[0].radiosity_intensity,
        36.5
    );
    assert_eq!(data.environment_state.dir_lights.len(), 1);
    assert!(data.environment_state.dir_lights[0].affects_terrain);
    assert_eq!(
        data.environment_state.dir_lights[0].radiosity_intensity,
        18.0
    );
    assert_eq!(data.world_state.raw_tasks[0].arguments.len(), 13);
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

    assert_eq!(data.static_state.global_light_keyframes.len(), 1);
    assert_eq!(
        data.static_state.global_light_keyframes[0]
            .terrain
            .fog_density,
        1.5
    );
    assert_eq!(
        data.static_state.global_light_keyframes[0]
            .object_category_four
            .link_setting,
        3
    );
    assert_eq!(data.static_state.global_light_keyframes[0].time, 12.0);

    let keyframe = &data.static_state.global_light_keyframes[0];
    assert_eq!(keyframe.sky_colour.red, 0.1);
    assert_eq!(keyframe.water_ambient.green, 0.5);
    assert_eq!(keyframe.water_colour.blue, 0.9);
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

    assert_eq!(data.static_state.dir_light_keyframes.len(), 1);
    assert_eq!(data.static_state.dir_light_keyframes[0].beta, 2.67);
    assert_eq!(
        data.static_state.dir_light_keyframes[0].back_colour.blue,
        0.18
    );
    assert_eq!(data.static_state.lightmap_infos.len(), 1);
    assert_eq!(data.static_state.lightmap_infos[0].filename, "obj00014");
    assert_lightmap_info_bake_fields(&data.static_state.lightmap_infos[0]);
}

/// Asserts LightmapInfo bake fields remain losslessly parsed metadata.
fn assert_lightmap_info_bake_fields(info: &crate::LightmapInfoRecord) {
    assert_eq!(info.texture_scale, 1.0);
    assert_eq!(info.passes, 1);
    assert_eq!(info.hemicube_resolution, 450);
    assert_eq!(info.dirlight_resolution, 1500);
    assert_eq!(info.gamma, 1.0);
    assert_eq!(info.max_radiosity_per_square_meter, 170.0);
    assert_eq!(info.indoors_ambient_light.red, 0.12);
}

#[test]
fn extracts_mipmap_control_record() {
    let record = task_call(
        "MipMapControl",
        4,
        vec![ident("TRUE"), int(1), float(-0.4), float(-0.5)],
    );
    let data = extract_with(vec![record]).expect("mipmap control extraction");

    let control = data
        .environment_state
        .mipmap_control
        .as_ref()
        .expect("mipmap control");

    assert!(control.lod_blend);
    assert_eq!(control.mipmap_mode, 1);
    assert_eq!(control.standard_lod_bias, -0.4);
    assert_eq!(control.trilinear_lod_bias, -0.5);
}

#[test]
fn malformed_mipmap_control_fields_fail_closed() {
    let record = task_call(
        "MipMapControl",
        4,
        vec![
            ident("TRUE"),
            string("not an int"),
            float(-0.4),
            float(-0.5),
        ],
    );
    let error = extract_with(vec![record]).expect_err("malformed control must fail closed");

    assert!(error.reason().contains("MipMap mode"));
}

#[test]
fn extracts_terrain_tile_maps_and_material_levels() {
    let data = extract_with(vec![tile_map_call(0), material_call(0)]).expect("terrain tables");

    assert_eq!(data.world_state.terrain.tile_maps.len(), 1);
    assert_eq!(data.world_state.terrain.materials.len(), 1);

    let tile_map = data.world_state.terrain.tile_map(0).expect("tile map zero");

    assert_eq!(tile_map.tiles.len(), 64);
    assert_eq!(tile_map.tiles[1], 1);

    let material = data.world_state.terrain.material(0).expect("material zero");

    assert_eq!(material.stored_field, 1);
    assert_eq!(material.levels.len(), 32);
    assert_eq!(material.levels[0].flag, 1);
    assert_eq!(material.levels[0].first_real, 2.0);
    assert_eq!(material.levels[0].scale_x, 1.0);
    assert_eq!(material.levels[0].tile_set_x, 0);
    assert_eq!(material.levels[0].scale_y, 1.0);
}
