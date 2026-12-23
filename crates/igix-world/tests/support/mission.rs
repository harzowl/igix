//! Synthetic mission records backing the static world fixture.

use igix_mission::{
    Building, Door, EditRigidObj, FlatSky, FlatSkyLayer, HeightMapTask, HumanPlayerSpawn,
    MissionData, MissionManifest, ObjectPosition, OrientationAngles, TerrainLightMapTask,
    TerrainMaterial, TerrainMaterialLevel, TerrainTables, TerrainTileMap, TextureModifier,
};
use igix_qvm::Value;

use super::data::SKY_TEXTURE_PATH;
use super::lighting::{
    color, dir_keyframe_records, dir_light_records, global_keyframe_records, global_light_records,
    header,
};

fn manifest() -> MissionManifest {
    let empty = || Value::String {
        text: String::new(),
    };

    MissionManifest {
        mission_id: 1,
        name_key: "Mission 1 Name".to_owned(),
        description_key: "Mission 1 Desc".to_owned(),
        next_mission_id: 2,
        level_resource_path: "missions/location0/level1".to_owned(),
        common_resource_path: "missions/location0/common".to_owned(),
        picture_resource: "mission1.spr".to_owned(),
        pending_field_empty_string: empty(),
        pending_field_duplicate_level_path: empty(),
        pending_field_location_directory: empty(),
        pending_field_level_directory: empty(),
    }
}

fn position(x: f32, y: f32, z: f32) -> ObjectPosition {
    ObjectPosition { x, y, z }
}

fn angles(third: f32) -> OrientationAngles {
    OrientationAngles {
        first: 0.0,
        second: 0.0,
        third,
    }
}

fn human(origin: (f32, f32, f32)) -> HumanPlayerSpawn {
    HumanPlayerSpawn {
        header: header(9, 0, "player"),
        position: position(origin.0, origin.1, origin.2),
        heading_model: igix_mission::placements::YawModelFields {
            gamma: 0.5,
            model: "prop".to_owned(),
        },
        team: 1,
    }
}

fn building(index: usize, pos: ObjectPosition, third: f32) -> Building {
    Building {
        header: header(index, 100 + index as i32, "building"),
        placement: igix_mission::placements::PlacedModelFields {
            position: pos,
            orientation: angles(third),
            model_name: igix_mission::placements::PlacedModelName {
                model: "prop".to_owned(),
            },
        },
    }
}

fn rigid(index: usize, pos: ObjectPosition) -> EditRigidObj {
    EditRigidObj {
        header: header(index, -1, "rigid"),
        position: pos,
        orientation: angles(0.0),
        model: "prop".to_owned(),
        dirlight_angular_effect: color(1.0, 1.0, 1.0),
        dirlight_ambient_effect: color(0.5, 0.5, 0.5),
    }
}

fn door(index: usize, pos: ObjectPosition) -> Door {
    Door {
        header: header(index, -1, "door"),
        position_start: pos,
        track: igix_mission::placements::DoorTrack {
            stop_x: 0.0,
            stop_y: 0.0,
            slider: 0.0,
        },
        orientation: angles(0.0),
        state: igix_mission::placements::DoorMotionState {
            model: "prop".to_owned(),
            max_angle: 0.0,
            open_time: 1.0,
            pickable: false,
            pick_lock_time: 4.0,
            locked_expression: String::new(),
            open_door_expression: String::new(),
            close_door_expression: String::new(),
            open_sound: String::new(),
            close_sound: String::new(),
            move_sound: String::new(),
        },
    }
}

fn placements(origin: (f32, f32, f32)) -> (Vec<Building>, Vec<EditRigidObj>, Vec<Door>) {
    let buildings = vec![
        building(
            0,
            position(origin.0 + 8192.0, origin.1 + 4096.0, origin.2 + 2048.0),
            std::f32::consts::FRAC_PI_2,
        ),
        building(
            3,
            position(origin.0 + 4096.0, origin.1, origin.2 + 4096.0),
            0.0,
        ),
    ];
    let rigid_objects = vec![rigid(1, position(origin.0 - 4096.0, origin.1, origin.2))];
    let doors = vec![door(2, position(origin.0, origin.1 + 8192.0, origin.2))];

    (buildings, rigid_objects, doors)
}

fn sky() -> FlatSky {
    FlatSky {
        header: header(20, -1, "TheSky"),
        fog_amount: 0.75,
        z_position: 4.0,
        distance: 100.0,
        fog_color: color(0.2, 0.3, 0.4),
        snap_colours: true,
        dome_angle_degrees: 15.0,
        top_colour: color(0.1, 0.2, 0.5),
        middle_colour_first: color(0.4, 0.5, 0.6),
        middle_colour_second: color(0.9, 0.9, 0.9),
        bottom_colour_first: color(0.7, 0.6, 0.5),
        bottom_colour_second: color(0.1, 0.1, 0.1),
    }
}

fn clouds() -> FlatSkyLayer {
    FlatSkyLayer {
        header: header(21, -1, "Clouds"),
        texture_file_name: SKY_TEXTURE_PATH.to_owned(),
        motion: igix_mission::environment::CloudLayerMotionFields {
            scale: 0.000_01,
            x_speed: 0.000_31,
            y_speed: 0.000_06,
            alpha: 1.0,
        },
        color: color(0.75, 0.96, 0.98),
    }
}

fn material(index: i32) -> TerrainMaterial {
    let level = TerrainMaterialLevel {
        flag: 1,
        first_real: 2.0,
        second_real: 0.0,
        scale_x: 1.0,
        tile_set_x: 0,
        scale_y: 1.0,
        tile_set_y: 0,
    };

    TerrainMaterial {
        material_index: index,
        stored_field: 1,
        levels: vec![level; 32],
    }
}

fn terrain_tables() -> TerrainTables {
    TerrainTables {
        tile_maps: vec![TerrainTileMap {
            tile_set_index: 0,
            tiles: vec![0; 64],
        }],
        materials: vec![material(0), material(1)],
    }
}

/// Builds one terrain anchor record at the authored origin and level.
fn terrain_anchor(level: i32) -> igix_mission::environment::TerrainAnchorFields {
    igix_mission::environment::TerrainAnchorFields {
        position: position(0.0, 0.0, 0.0),
        level_field: igix_mission::environment::TerrainLevelField { level },
    }
}

fn modifiers() -> Vec<TextureModifier> {
    vec![TextureModifier {
        header: header(30, -1, "grass"),
        terrain_anchor_fields: terrain_anchor(5),
        material_index: 1,
        bitmap_id: 2,
        size: 32,
        is_edit: false,
    }]
}

fn height_maps() -> Vec<HeightMapTask> {
    vec![HeightMapTask {
        header: header(31, -1, "height"),
        terrain_anchor_fields: terrain_anchor(5),
        size: 32,
        is_edit: false,
        bitmap_id: 0,
        normal_smooth: 8,
        blur_smooth: 7,
    }]
}

fn light_maps() -> Vec<TerrainLightMapTask> {
    vec![TerrainLightMapTask {
        header: header(32, -1, "light"),
        position: position(0.0, 0.0, 0.0),
        level: 0,
        size: 16,
        texture_index: 0,
        generated_when_created: true,
    }]
}

/// Builds an empty mission model state section.
fn empty_model_state() -> igix_mission::extractor::MissionModelData {
    igix_mission::extractor::MissionModelData {
        static_models: Vec::new(),
        trains: Vec::new(),
        patrol_paths: Vec::default(),
        patrol_commands: Vec::default(),
        human_ai: Vec::default(),
        guns: Vec::default(),
        add_ammo: Vec::default(),
    }
}

/// Builds an empty mission summary state section.
fn empty_summary_state() -> igix_mission::extractor::MissionSummaryData {
    igix_mission::extractor::MissionSummaryData {
        gun_pickups: Vec::default(),
        ammo_pickups: Vec::default(),
        ai_graph_tasks: Vec::default(),
        ai_graphs: Vec::default(),
        unknown_task_types: Vec::new(),
        unknown_declaration_types: Vec::new(),
    }
}

pub fn default_mission() -> MissionData {
    let origin = (4096.0, -8192.0, 12288.0);
    let (buildings, rigid_objects, doors) = placements(origin);

    MissionData {
        world_state: igix_mission::extractor::MissionWorldData {
            manifest: manifest(),
            declarations: Vec::new(),
            raw_tasks: Vec::new(),
            buildings,
            rigid_objects,
            doors,
            human_players: vec![human(origin)],
            terrain: terrain_tables(),
            flat_skies: vec![sky()],
        },
        environment_state: igix_mission::extractor::MissionEnvironmentData {
            flat_sky_layers: vec![clouds()],
            texture_modifiers: modifiers(),
            height_maps: height_maps(),
            terrain_discards: Vec::new(),
            terrain_light_maps: light_maps(),
            global_lights: global_light_records(),
            dir_lights: dir_light_records(),
            mipmap_control: None,
        },
        lod_state: igix_mission::extractor::MissionLodData::default(),
        static_state: igix_mission::extractor::MissionStaticData {
            global_light_keyframes: global_keyframe_records(),
            dir_light_keyframes: dir_keyframe_records(),
            lightmap_infos: Vec::new(),
            terminals: Vec::new(),
            switches: Vec::new(),
            wires: Vec::new(),
            fences: Vec::new(),
        },
        effect_state: igix_mission::extractor::MissionEffectData {
            spline_waypoints: Vec::new(),
            spline_objects: Vec::new(),
            security_cameras: Vec::new(),
            explode_objects: Vec::new(),
            smoke_effects: Vec::default(),
            rain_effects: Vec::default(),
            mine_fields: Vec::default(),
        },
        model_state: empty_model_state(),
        summary_state: empty_summary_state(),
    }
}
