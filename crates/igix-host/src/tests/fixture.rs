//! Synthetic world and render fixture for host tests.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::MissionManifest;
use igix_qvm::Value;
use igix_render::RenderSceneData;
use igix_world::{
    DirectionalLightState, LightingScene, MaterialDrawState, PlayerSpawn, Rgba8, SceneColor,
    SceneDirection, SkyScene, StaticLightCategory, TerrainPassStates, TerrainScene, WorldScene,
    WorldStats,
};

/// Builds a minimal valid world with non-zero stats for host formatting tests.
pub(crate) fn world() -> WorldScene {
    let stats = WorldStats {
        raw_task_count: 12,
        building_count: 2,
        rigid_object_count: 3,
        door_count: 1,
        static_object_count: 0,
        spline_segment_count: 0,
        wire_count: 0,
        static_placement_count: 6,
        human_player_count: 1,
        terrain_cell_count: 9,
        terrain_triangle_count: 15,
        terrain_material_count: 4,
        terrain_tile_map_count: 2,
        terrain_texture_count: 5,
        sky_layer_count: 2,
        loaded_model_count: 3,
        loaded_texture_count: 7,
        loaded_mesh_section_count: 8,
        warning_count: 1,
        error_count: 0,
        ..WorldStats::default()
    };

    WorldScene {
        manifest: manifest(),
        origin_raw: RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        origin_engine: EnginePosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        spawn: spawn(),
        hud: igix_world::HudScene::default(),
        presentation_objects: Vec::default(),
        cursor: igix_world::CursorScene::default(),
        view_model: igix_world::ViewModelScene::default(),
        models: Vec::new(),
        placements: Vec::new(),
        model_textures: Vec::new(),
        terrain: terrain(),
        terrain_source: igix_world::TerrainSource::default(),
        terrain_textures: Vec::new(),
        lightmap_textures: Vec::new(),
        object_lightmap_textures: Vec::new(),
        sky: sky(),
        lighting: lighting(),
        stats,
        dynamics: igix_world::SceneDynamics::default(),
    }
}

/// Builds render scene data together with the source world.
pub(crate) fn world_and_render() -> (WorldScene, RenderSceneData) {
    let world = world();
    let render = RenderSceneData::from_world(&world);

    (world, render)
}

/// Builds the synthetic mission manifest.
fn manifest() -> MissionManifest {
    let blank = || Value::String {
        text: String::new(),
    };

    MissionManifest {
        pending_field_level_directory: blank(),
        pending_field_location_directory: blank(),
        pending_field_duplicate_level_path: blank(),
        pending_field_empty_string: blank(),
        description_key: "Synthetic Description".to_owned(),
        name_key: "Synthetic Mission".to_owned(),
        picture_resource: "synthetic.spr".to_owned(),
        common_resource_path: "missions/location0/common".to_owned(),
        level_resource_path: "missions/location0/level1".to_owned(),
        next_mission_id: 2,
        mission_id: 1,
    }
}

/// Builds a spawn pose with non-zero orientation for camera assertions.
fn spawn() -> PlayerSpawn {
    PlayerSpawn {
        camera_pitch: 0.1,
        camera_yaw: 0.5,
        render_position: RenderPosition {
            z: 0.0,
            y: 0.0,
            x: 0.0,
        },
        source_raw: RawPosition {
            z: 0.0,
            y: 0.0,
            x: 0.0,
        },
        team: 1,
        model: "player".to_owned(),
    }
}

/// Builds an empty terrain scene with baseline pass states.
fn terrain() -> TerrainScene {
    TerrainScene {
        pass_states: TerrainPassStates::baseline(),
        lightmaps: Vec::new(),
        height_maps: Vec::new(),
        modifiers: Vec::new(),
        discards: Vec::new(),
        materials: Vec::new(),
        tile_maps: Vec::new(),
        mesh_groups: Vec::new(),
        cells: Vec::new(),
    }
}

/// Builds a static sky with six gradient stops and no cloud textures.
fn sky() -> SkyScene {
    let colour = SceneColor::new(0.2, 0.4, 0.6);

    SkyScene {
        cloud_state: MaterialDrawState::sky_cloud(),
        dome_state: MaterialDrawState::sky_dome(),
        textures: Vec::new(),
        cloud_layers: Vec::new(),
        dome_stops: vec![colour; 6],
        bottom_colour_second: colour,
        bottom_colour_first: colour,
        middle_colour_second: colour,
        middle_colour_first: colour,
        top_colour: colour,
        snap_colours: true,
        dome_angle_radians: 0.25,
        distance: 100.0,
        z_position: 4.0,
        fog_amount: 0.5,
        clear_colour: colour,
    }
}

/// Builds static lighting with five categories and a 256-entry palette.
fn lighting() -> LightingScene {
    let category = StaticLightCategory {
        ambient_colour: SceneColor::new(0.3, 0.3, 0.3),
        fog_colour: SceneColor::new(0.5, 0.5, 0.5),
        fog_density: 0.1,
    };

    LightingScene {
        terrain_palette: vec![
            Rgba8 {
                alpha: 255,
                blue: 128,
                green: 128,
                red: 128,
            };
            256
        ],
        global_keyframe_time: 0.0,
        water_colour: SceneColor::new(0.1, 0.2, 0.3),
        water_ambient: SceneColor::new(0.2, 0.3, 0.4),
        sky_colour: SceneColor::new(0.5, 0.6, 0.8),
        dirlight: DirectionalLightState {
            has_task: true,
            time: 0.0,
            radiosity_intensity: 1.0,
            affects_objects: true,
            affects_terrain: true,
            back_colour: SceneColor::new(0.1, 0.1, 0.1),
            front_colour: SceneColor::new(1.0, 1.0, 1.0),
            direction: SceneDirection {
                z: 0.0,
                y: 1.0,
                x: 0.0,
            },
        },
        global_light: None,
        object_category_four: category,
        object_category_three: category,
        object_category_two: category,
        object_category_one: category,
        terrain: category,
    }
}
