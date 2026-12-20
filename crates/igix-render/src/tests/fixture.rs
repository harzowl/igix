//! Synthetic world scene fixture for renderer planning tests.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::MissionManifest;
use igix_qvm::Value;
use igix_world::{
    AxisAlignedBounds, DirectionalLightState, LightingScene, MaterialDrawState,
    ModelLightmapBinding, ModelMesh, ModelMeshSection, ModelPlacement, ModelVertex, PlacementKind,
    PlayerSpawn, Rgba8, SceneColor, SceneDirection, SceneNormal, SceneRotation, SceneTexture,
    SceneTransform, SkyCloudLayer, SkyScene, StaticLightCategory, TerrainLightmapBinding,
    TerrainMeshGroup, TerrainMeshVertex, TerrainPass, TerrainScene, TextureCoordinate,
    TextureSampler, WorldScene, WorldStats,
};

/// Builds a complete small world covering all renderer input families.
pub(crate) fn synthetic_scene() -> WorldScene {
    let terrain_texture = texture("terrain", 1, 1, TextureSampler::terrain());
    let lightmap_texture = texture("lightmap", 1, 1, TextureSampler::terrain());
    let sky_texture = texture("clouds", 1, 1, TextureSampler::model());

    WorldScene {
        manifest: manifest(),
        origin_raw: RawPosition {
            x: 4096.0,
            y: 0.0,
            z: 0.0,
        },
        origin_engine: EnginePosition {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
        spawn: view_spawn(),
        models: vec![ModelMesh {
            model_name: "prop".to_owned(),
            sections: vec![textured_section(), untextured_section(), empty_section()],
            bounds: Some(bounds(-1.0, -1.0, -1.0, 1.0, 1.0, 1.0)),
            bounding_radius: 1.5,
            attachments: Vec::new(),
            magic_vertices: Vec::new(),
            collision_parts: Vec::new(),
        }],
        placements: vec![
            placement((2.0, 0.0, 10.0), 0),
            placement((-2.0, 1.0, 12.0), 1),
        ],
        model_textures: vec![wall_texture()],
        terrain: terrain_scene(),
        terrain_source: igix_world::TerrainSource::default(),
        terrain_textures: vec![terrain_texture],
        lightmap_textures: vec![lightmap_texture],
        object_lightmap_textures: Vec::new(),
        sky: sky_scene(sky_texture),
        lighting: lighting_scene(),
        stats: WorldStats::default(),
        dynamics: igix_world::SceneDynamics::default(),
        hud: igix_world::HudScene::default(),
        presentation_objects: Vec::new(),
        cursor: igix_world::CursorScene::default(),
        view_model: igix_world::ViewModelScene::default(),
    }
}

/// Adds one single-pixel object lightmap page and binds it to the first placement.
pub(crate) fn add_object_lightmap_page(world: &mut WorldScene) {
    let page = texture("obj00000_00000/page0", 1, 1, TextureSampler::terrain());

    world.object_lightmap_textures.push(page);
    world.models[0].sections[0].lightmap_page = Some(0);
    world.placements[0].lightmap = Some(ModelLightmapBinding {
        logical_name: "obj00000".to_owned(),
        ref_index: 0,
        page_texture_indices: vec![0],
    });
}

/// Builds synthetic spawn metadata for view-model checks.
#[rustfmt::skip]
fn view_spawn() -> PlayerSpawn {
    PlayerSpawn {
        model: "prop".to_owned(),
        team: 1,
        source_raw: RawPosition { x: 4096.0, y: 0.0, z: 0.0 },
        render_position: RenderPosition { x: 0.0, y: 0.0, z: 0.0 },
        camera_yaw: 0.4,
        camera_pitch: 0.1,
    }
}

/// Builds a 2x2 wall texture with four distinct display pixels.
fn wall_texture() -> SceneTexture {
    SceneTexture {
        name: "wall".to_owned(),
        width: 2,
        height: 2,
        pixels: vec![
            rgba(255, 0, 0, 255),
            rgba(0, 255, 0, 255),
            rgba(0, 0, 255, 255),
            rgba(255, 255, 0, 128),
        ],
        sampler: TextureSampler::model(),
        has_alpha: true,
    }
}

/// Constructs one display-space RGBA pixel.
fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Rgba8 {
    Rgba8 {
        red,
        green,
        blue,
        alpha,
    }
}

/// Builds a mission manifest with placeholder pending values.
fn manifest() -> MissionManifest {
    let empty = || Value::String {
        text: String::new(),
    };

    MissionManifest {
        mission_id: 7,
        name_key: "Synthetic Name".to_owned(),
        description_key: "Synthetic Description".to_owned(),
        next_mission_id: 8,
        level_resource_path: "missions/location0/level1".to_owned(),
        common_resource_path: "missions/location0/common".to_owned(),
        picture_resource: "synthetic.spr".to_owned(),
        pending_field_empty_string: empty(),
        pending_field_duplicate_level_path: empty(),
        pending_field_location_directory: empty(),
        pending_field_level_directory: empty(),
    }
}

/// Builds one solid-colour texture using the supplied sampler.
fn texture(name: &str, width: u32, height: u32, sampler: TextureSampler) -> SceneTexture {
    let pixel = rgba(32, 64, 128, 255);

    SceneTexture {
        name: name.to_owned(),
        width,
        height,
        pixels: vec![pixel; (width * height) as usize],
        sampler,
        has_alpha: false,
    }
}

/// Builds an axis-aligned bounding box from inclusive corners.
fn bounds(
    min_x: f32,
    min_y: f32,
    min_z: f32,
    max_x: f32,
    max_y: f32,
    max_z: f32,
) -> AxisAlignedBounds {
    AxisAlignedBounds {
        min: RenderPosition {
            x: min_x,
            y: min_y,
            z: min_z,
        },
        max: RenderPosition {
            x: max_x,
            y: max_y,
            z: max_z,
        },
    }
}

/// Builds one triangle of model vertices with optional secondary UVs.
fn model_vertices(secondary: bool) -> Vec<ModelVertex> {
    let rows = [
        (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32),
        (1.0, 0.0, 0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0, 0.0, 1.0),
    ];

    rows.into_iter()
        .map(|(x, y, z, u, v)| ModelVertex {
            position: RenderPosition { x, y, z },
            normal: SceneNormal {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            uv: TextureCoordinate { u, v },
            secondary_uv: secondary.then_some(TextureCoordinate { u: v, v: u }),
            colour: Rgba8 {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 255,
            },
        })
        .collect()
}

/// Builds one non-empty model section bound to the optional texture index.
fn section(
    texture_slot: Option<u16>,
    texture_index: Option<usize>,
    secondary: bool,
) -> ModelMeshSection {
    ModelMeshSection {
        texture_slot,
        texture_name: texture_index.map(|_| "wall".to_owned()),
        texture_index,
        vertices: model_vertices(secondary),
        indices: vec![0, 1, 2],
        bounds: Some(bounds(0.0, 0.0, 0.0, 1.0, 1.0, 0.0)),
        lightmap_page: None,
        raw_header: vec![0xaa; 0x1c],
        draw_state: MaterialDrawState::model_section(),
    }
}

/// Builds the textured model section.
fn textured_section() -> ModelMeshSection {
    section(Some(0), Some(0), true)
}

/// Builds the untextured model section.
fn untextured_section() -> ModelMeshSection {
    section(None, None, false)
}

/// Builds an empty section that renderer planning must skip.
fn empty_section() -> ModelMeshSection {
    let mut empty = section(None, None, false);

    empty.vertices.clear();
    empty.indices.clear();

    empty
}

/// Builds one static placement with a compact local bounding box.
fn placement(origin: (f32, f32, f32), task_index: usize) -> ModelPlacement {
    let render_bounds = bounds(
        origin.0 - 1.0,
        origin.1 - 1.0,
        origin.2 - 1.0,
        origin.0 + 1.0,
        origin.1 + 1.0,
        origin.2 + 1.0,
    );

    ModelPlacement {
        kind: PlacementKind::Building,
        model_name: "prop".to_owned(),
        mesh_index: 0,
        raw_task_index: task_index,
        model_instance_index: 0,
        transform: SceneTransform {
            translation: RenderPosition {
                x: origin.0,
                y: origin.1,
                z: origin.2,
            },
            rotation: SceneRotation::identity(),
        },
        source_position: RawPosition {
            x: f64::from(origin.0),
            y: f64::from(origin.1),
            z: f64::from(origin.2),
        },
        render_bounds,
        local_radius: 1.5,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: Vec::new(),
    }
}

/// Builds one terrain mesh vertex with distinct base and lightmap UVs.
fn terrain_vertex(index: f32) -> TerrainMeshVertex {
    TerrainMeshVertex {
        position: RenderPosition {
            x: index,
            y: 0.0,
            z: index * 0.5,
        },
        coarse_position: RenderPosition {
            x: index,
            y: 0.0,
            z: index * 0.5,
        },
        normal: SceneNormal {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        base_uv: TextureCoordinate {
            u: index * 0.25,
            v: index * 0.5,
        },
        lightmap_uv: TextureCoordinate {
            u: index * 0.125,
            v: index * 0.375,
        },
        morph_origin: RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        morph_unit: 0.75,
        morph_displacement: 0.25,
        mask_mode: 1,
        uv_scale: 0.5,
        uv_axis_mode: 2,
        lightmap_uv_scale: 0.25,
    }
}

/// Builds one terrain mesh group for the base or additive pass.
fn terrain_group(pass: TerrainPass, texture: usize, lightmap: bool) -> TerrainMeshGroup {
    let vertices = vec![
        terrain_vertex(0.0),
        terrain_vertex(1.0),
        terrain_vertex(2.0),
    ];

    TerrainMeshGroup {
        cell_index: 1,
        material_index: if pass == TerrainPass::Base { 0 } else { 1 },
        level: 0,
        pass,
        base_texture_index: texture,
        secondary_texture_index: texture,
        lightmap: lightmap.then_some(TerrainLightmapBinding {
            texture_index: 0,
            task_index: 7,
        }),
        cell_primary: pass == TerrainPass::Base,
        vertices,
        indices: vec![0, 1, 2],
        bounds: bounds(0.0, 0.0, 0.0, 2.0, 0.0, 1.0),
    }
}

/// Builds a compact terrain scene with base, additive and lightmap inputs.
fn terrain_scene() -> TerrainScene {
    let mut scene = TerrainScene::empty();

    scene.mesh_groups = vec![
        terrain_group(TerrainPass::Base, 0, true),
        terrain_group(TerrainPass::Additive, 0, false),
    ];

    scene
}

/// Builds a sky scene with two cloud layers sharing one texture.
fn sky_scene(texture: SceneTexture) -> SkyScene {
    let colour = SceneColor::new(0.2, 0.4, 0.6);
    let cloud = SkyCloudLayer {
        texture_file_name: "clouds.tex".to_owned(),
        texture_index: 0,
        scale: 0.000_01,
        x_speed: 0.000_31,
        y_speed: 0.000_06,
        alpha: 0.8,
        tint: SceneColor::new(0.75, 0.9, 1.0),
    };

    SkyScene {
        clear_colour: SceneColor::new(0.1, 0.2, 0.3),
        fog_amount: 0.75,
        z_position: 4.0,
        distance: 100.0,
        dome_angle_radians: 15.0_f32.to_radians(),
        snap_colours: true,
        top_colour: colour,
        middle_colour_first: colour,
        middle_colour_second: colour,
        bottom_colour_first: colour,
        bottom_colour_second: colour,
        dome_stops: vec![colour; 6],
        cloud_layers: vec![cloud.clone(), cloud],
        textures: vec![texture],
        dome_state: MaterialDrawState::sky_dome(),
        cloud_state: MaterialDrawState::sky_cloud(),
    }
}

/// Builds one static lighting category.
fn category(ambient: f32, fog: f32, density: f32) -> StaticLightCategory {
    StaticLightCategory {
        ambient_colour: SceneColor::new(ambient, ambient, ambient),
        fog_colour: SceneColor::new(fog, fog, fog),
        fog_density: density,
    }
}

/// Builds static mission lighting with non-zero directional and fog values.
fn lighting_scene() -> LightingScene {
    let ramp = rgba(128, 128, 128, 255);

    LightingScene {
        terrain: category(0.25, 0.5, 0.05),
        object_category_one: category(0.3, 0.6, 0.1),
        object_category_two: category(0.35, 0.65, 0.15),
        object_category_three: category(0.4, 0.7, 0.2),
        object_category_four: category(0.45, 0.75, 0.25),
        global_light: None,
        dirlight: DirectionalLightState {
            direction: SceneDirection {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            front_colour: SceneColor::new(1.0, 0.5, 0.25),
            back_colour: SceneColor::new(0.1, 0.2, 0.3),
            affects_terrain: true,
            affects_objects: true,
            radiosity_intensity: 1.0,
            time: 0.0,
            has_task: true,
        },
        sky_colour: SceneColor::new(0.5, 0.6, 0.8),
        water_ambient: SceneColor::new(0.2, 0.3, 0.4),
        water_colour: SceneColor::new(0.1, 0.2, 0.3),
        global_keyframe_time: 0.0,
        terrain_palette: vec![ramp; 256],
    }
}
