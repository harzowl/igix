//! End-to-end static world assembly from mission data and retail resources.

use igix_assets::{DataRoot, ResourceStore};
use igix_core::{EnginePosition, MissionPath, RawPosition, RenderPosition};
use igix_mission::{MissionData, MissionManifest};

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{
    ProvisionalMarker, SceneRotation, SceneTransform, raw_position, rebase_engine,
};
use crate::lighting::{LightingScene, build_lighting};
use crate::model::{ModelMesh, ModelPlacement, MtpCatalog, load_models, load_mtp_catalog};
use crate::scene_markers::PROVISIONAL_MARKERS;
use crate::sky::{SkyScene, build_sky};
use crate::terrain::{TerrainScene, TerrainSource, load_terrain};
use crate::texture::SceneTexture;

/// Standing eye offset above the HumanPlayer task origin, in engine metres.
///
/// Provisional until playtest confirms the spawn eye height; the task origin
/// remains the world rebasing anchor.
const PLAYER_EYE_OFFSET_METRES: f64 = 0.69;

/// Spawn anchor and initial camera orientation derived from `HumanPlayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSpawn {
    /// Player model stem from the typed `HumanPlayer` task.
    pub model: String,

    /// Script team identifier copied from the spawn task.
    pub team: i32,

    /// Raw spawn position anchoring the render-local origin.
    pub source_raw: RawPosition,

    /// Render-local camera translation: the anchored origin raised to standing eye height.
    pub render_position: RenderPosition,

    /// Initial engine camera yaw derived as raw gamma plus pi.
    pub camera_yaw: f32,

    /// Initial engine camera pitch; zero for the static spawn view.
    pub camera_pitch: f32,
}

/// Structural counts displayed by the debug HUD and asserted by tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldStats {
    /// Number of lossless Task_New records extracted from mission scripts.
    pub raw_task_count: usize,

    /// Number of typed `Building` placements.
    pub building_count: usize,

    /// Number of typed `EditRigidObj` placements.
    pub rigid_object_count: usize,

    /// Number of typed `Door` placements.
    pub door_count: usize,

    /// Number of additional static object model placements.
    pub static_object_count: usize,

    /// Number of generated static spline segment placements.
    pub spline_segment_count: usize,

    /// Number of generated linear wire placements.
    pub wire_count: usize,

    /// Total building, rigid-object and door placements.
    pub static_placement_count: usize,

    /// Number of typed `HumanPlayer` spawns.
    pub human_player_count: usize,

    /// Number of control-tree cells including the null slot.
    pub terrain_cell_count: usize,

    /// Number of leaf cells reached by traversal.
    pub terrain_leaf_count: usize,

    /// Number of distinct parsed `.cmd` geometry blocks.
    pub terrain_geometry_block_count: usize,

    /// Sum of triangle words across all parsed geometry blocks.
    pub terrain_triangle_count: usize,

    /// Sum of vertices across all parsed geometry blocks.
    pub terrain_vertex_count: usize,

    /// Sum of group-B reference vertices across all geometry blocks.
    pub terrain_group_b_vertex_count: usize,

    /// Number of generated leaf-cell material mesh groups.
    pub terrain_mesh_group_count: usize,

    /// Sum of triangle counts across generated terrain mesh groups.
    pub terrain_mesh_triangle_count: usize,

    /// Number of terrain material tables from the terrain script.
    pub terrain_material_count: usize,

    /// Number of terrain tile maps from the terrain script.
    pub terrain_tile_map_count: usize,

    /// Number of decoded terrain atlas textures.
    pub terrain_texture_count: usize,

    /// Number of snapped texture-modifier placements.
    pub terrain_modifier_count: usize,

    /// Number of snapped heightmap placements.
    pub terrain_height_map_count: usize,

    /// Number of typed terrain lightmap placements.
    pub terrain_lightmap_count: usize,

    /// Number of decoded indexed lightmap textures.
    pub lightmap_texture_count: usize,

    /// Number of sky cloud layers extracted from mission tasks.
    pub sky_layer_count: usize,

    /// Number of decoded sky cloud textures.
    pub sky_texture_count: usize,

    /// Number of decoded object lightmap pages.
    pub object_lightmap_texture_count: usize,

    /// Number of unique loaded model meshes.
    pub loaded_model_count: usize,

    /// Number of unique loaded model textures.
    pub loaded_texture_count: usize,

    /// Number of material sections across unique loaded models.
    pub loaded_mesh_section_count: usize,

    /// Number of warnings accumulated during world assembly.
    pub warning_count: usize,

    /// Number of errors accumulated during world assembly.
    pub error_count: usize,
}

/// Complete Bevy-free static scene for one mission.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldScene {
    /// Extracted mission manifest copied into the scene boundary.
    pub manifest: MissionManifest,

    /// Raw player spawn position used as the rebasing anchor.
    pub origin_raw: RawPosition,

    /// Engine-space player spawn position before render-local rebasing.
    pub origin_engine: EnginePosition,

    /// Player spawn and initial camera pose anchored at render-local zero.
    pub spawn: PlayerSpawn,

    /// Shared decoded model meshes keyed by `ModelPlacement::mesh_index`.
    pub models: Vec<ModelMesh>,

    /// Static building, rigid-prop and door placements in task order.
    pub placements: Vec<ModelPlacement>,

    /// Unique decoded model textures referenced by model sections.
    pub model_textures: Vec<SceneTexture>,

    /// Terrain cells, spawn-camera mesh groups, tables and pass states.
    pub terrain: TerrainScene,

    /// Owned terrain source retained for camera-relative LOD rebuilds.
    pub terrain_source: TerrainSource,

    /// Decoded terrain atlas block textures.
    pub terrain_textures: Vec<SceneTexture>,

    /// Decoded indexed lightmap textures in `.lmp` chunk order.
    pub lightmap_textures: Vec<SceneTexture>,

    /// Decoded `.olm` object lightmap pages in first-binding order.
    pub object_lightmap_textures: Vec<SceneTexture>,

    /// Flat-sky dome parameters, cloud layers and decoded cloud textures.
    pub sky: SkyScene,

    /// Static mission-start lighting, fog categories and terrain palette.
    pub lighting: LightingScene,

    /// Structural counts for diagnostics, tests and the debug HUD.
    pub stats: WorldStats,

    /// Runtime animation, look-aiming, patrol and vehicle/train motion data.
    pub dynamics: crate::SceneDynamics,
}

impl WorldScene {
    /// Returns stable provisional assumptions attached to this scene build.
    #[must_use]
    pub fn provisional_markers(&self) -> &'static [ProvisionalMarker] {
        PROVISIONAL_MARKERS
    }

    /// Returns the spawn transform that places the camera at render-local zero.
    #[must_use]
    pub fn spawn_transform(&self) -> SceneTransform {
        SceneTransform {
            translation: self.spawn.render_position,
            rotation: SceneRotation::identity(),
        }
    }
}

/// Loads a mission through bootstrap extraction and assembles its static world.
pub fn load_world(root: &DataRoot, mission: &MissionPath) -> Result<WorldScene, WorldError> {
    let data = igix_mission::load_mission(root, mission)
        .map_err(|error| WorldError::from_mission(&error))?;

    build_world(root, &data)
}

/// Assembles a static world scene from already-extracted mission records.
pub fn build_world(root: &DataRoot, mission: &MissionData) -> Result<WorldScene, WorldError> {
    let (store, catalog) = open_world_resources(root, mission)?;
    let level_path = &mission.manifest.level_resource_path;
    let (origin_raw, origin_engine, spawn) = build_spawn(mission)?;
    let lighting = build_lighting(mission);
    let sky = build_sky(mission, &store)?;
    let magic_objects = igix_mission::load_magic_object_config(root)
        .map_err(|error| WorldError::from_mission(&error))?;
    let mut models = load_models(mission, &store, &catalog, origin_engine, &magic_objects)?;
    let object_lightmap_textures =
        load_placement_lightmaps(mission, &store, &catalog, &mut models)?;
    let terrain = load_terrain(
        mission,
        &store,
        level_path,
        origin_raw,
        spawn.render_position,
        &lighting.terrain_palette,
    )?;

    finish_model_lighting(&mut models, &terrain, &lighting, origin_raw, origin_engine);

    let dynamics = crate::dynamics::build_dynamics(mission, &models, &models.placements);

    let stats = assemble_stats(
        mission,
        &terrain,
        &models,
        &sky,
        object_lightmap_textures.len(),
    );

    Ok(WorldScene {
        manifest: mission.manifest.clone(),
        origin_raw,
        origin_engine,
        spawn,
        models: models.models,
        placements: models.placements,
        model_textures: models.textures,
        terrain: terrain.scene,
        terrain_source: terrain.source,
        terrain_textures: terrain.textures,
        lightmap_textures: terrain.lightmap_textures,
        object_lightmap_textures,
        sky,
        lighting,
        stats,
        dynamics,
    })
}

/// Grounds character placements and bakes unbound placement vertex lighting.
fn finish_model_lighting(
    models: &mut crate::model::ModelLoad,
    terrain: &crate::terrain::TerrainLoad,
    lighting: &LightingScene,
    origin_raw: RawPosition,
    origin_engine: EnginePosition,
) {
    crate::model::ground_character_placements(
        &mut models.placements,
        &models.models,
        &terrain.scene,
        origin_engine,
    );
    crate::baked_light::bake_unbound_lighting(
        &mut models.placements,
        &models.models,
        &terrain.scene,
        &terrain.lightmap_textures,
        lighting,
        origin_raw,
    );
}

/// Builds the mounted archives and model-to-texture catalog for one mission.
fn open_world_resources(
    root: &DataRoot,
    mission: &MissionData,
) -> Result<(ResourceStore, MtpCatalog), WorldError> {
    let level_path = &mission.manifest.level_resource_path;
    let common_path = &mission.manifest.common_resource_path;
    let level_package = package_name(level_path);
    let common_package = package_name(common_path);
    let mut store = ResourceStore::new(root.clone());

    mount_world_archives(
        &mut store,
        level_path,
        &level_package,
        common_path,
        &common_package,
    )?;

    let catalog = load_mtp_catalog(
        &store,
        level_path,
        &level_package,
        common_path,
        &common_package,
    )?;

    Ok((store, catalog))
}

/// Loads object lightmaps and attaches bindings to matching placements.
fn load_placement_lightmaps(
    mission: &MissionData,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    models: &mut crate::model::ModelLoad,
) -> Result<Vec<SceneTexture>, WorldError> {
    let lightmaps = crate::object_lightmap::load_object_lightmaps(
        mission,
        store,
        catalog,
        &models.models,
        &models.placements,
    )?;

    for placement in &mut models.placements {
        let key = crate::object_lightmap::placement_key(placement);

        placement.lightmap = lightmaps.bindings.get(&key).cloned();
    }

    Ok(lightmaps.textures)
}

/// Derives the level or common package stem from a manifest resource path.
fn package_name(path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let last = segments.last().copied().unwrap_or("level");

    if last == "common" && segments.len() >= 2 {
        return segments[segments.len() - 2].to_owned();
    }

    last.to_owned()
}

/// Mounts the four required model/texture archives in first-wins order.
fn mount_world_archives(
    store: &mut ResourceStore,
    level_path: &str,
    level_package: &str,
    common_path: &str,
    common_package: &str,
) -> Result<(), WorldError> {
    let paths = [
        format!("{level_path}/models/{level_package}.res"),
        format!("{level_path}/textures/{level_package}.res"),
        format!("{common_path}/models/{common_package}.res"),
        format!("{common_path}/textures/{common_package}.res"),
    ];

    for path in &paths {
        store
            .mount_archive(path)
            .map_err(|error| WorldError::from_asset(&error))?;
    }

    Ok(())
}

/// Extracts the unique human spawn anchor and initial camera orientation.
fn build_spawn(
    mission: &MissionData,
) -> Result<(RawPosition, EnginePosition, PlayerSpawn), WorldError> {
    if mission.human_players.len() != 1 {
        return Err(WorldError::context(
            WorldErrorKind::MissingContext,
            "HumanPlayer",
            format!(
                "expected exactly one HumanPlayer spawn, found {}",
                mission.human_players.len()
            ),
        ));
    }

    let human = &mission.human_players[0];

    if !human.position.x.is_finite()
        || !human.position.y.is_finite()
        || !human.position.z.is_finite()
        || !human.gamma.is_finite()
    {
        return Err(WorldError::context(
            WorldErrorKind::InvalidScene,
            "HumanPlayer",
            "spawn position and gamma must be finite",
        ));
    }

    let origin_raw = raw_position(human.position.x, human.position.y, human.position.z);
    let origin_engine = origin_raw.to_engine();
    let eye_engine = EnginePosition {
        y: origin_engine.y + PLAYER_EYE_OFFSET_METRES,
        ..origin_engine
    };
    let render_position = rebase_engine(eye_engine, origin_engine);
    let spawn = PlayerSpawn {
        model: human.model.clone(),
        team: human.team,
        source_raw: origin_raw,
        render_position,
        camera_yaw: human.gamma + std::f32::consts::PI,
        camera_pitch: 0.0,
    };

    Ok((origin_raw, origin_engine, spawn))
}

/// Collects measured structural counters from assembled world parts.
fn assemble_stats(
    mission: &MissionData,
    terrain: &crate::terrain::TerrainLoad,
    models: &crate::model::ModelLoad,
    sky: &SkyScene,
    object_lightmap_texture_count: usize,
) -> WorldStats {
    let (static_object_count, spline_segment_count, wire_count) =
        crate::static_objects::placement_kind_counts(models);

    WorldStats {
        raw_task_count: mission.raw_tasks.len(),
        building_count: mission.buildings.len(),
        rigid_object_count: mission.rigid_objects.len(),
        door_count: mission.doors.len(),
        static_object_count,
        spline_segment_count,
        wire_count,
        static_placement_count: mission.buildings.len()
            + mission.rigid_objects.len()
            + mission.doors.len(),
        human_player_count: mission.human_players.len(),
        terrain_cell_count: terrain.control_cell_count,
        terrain_leaf_count: terrain.leaf_count,
        terrain_geometry_block_count: terrain.geometry_block_count,
        terrain_triangle_count: terrain.triangle_count,
        terrain_vertex_count: terrain.vertex_count,
        terrain_group_b_vertex_count: terrain.group_b_vertex_count,
        terrain_mesh_group_count: terrain.mesh_group_count,
        terrain_mesh_triangle_count: terrain.mesh_triangle_count,
        terrain_material_count: mission.terrain.materials.len(),
        terrain_tile_map_count: mission.terrain.tile_maps.len(),
        terrain_texture_count: terrain.textures.len(),
        terrain_modifier_count: mission.texture_modifiers.len(),
        terrain_height_map_count: mission.height_maps.len(),
        terrain_lightmap_count: mission.terrain_light_maps.len(),
        lightmap_texture_count: terrain.lightmap_textures.len(),
        sky_layer_count: sky.cloud_layers.len(),
        sky_texture_count: sky.textures.len(),
        object_lightmap_texture_count,
        loaded_model_count: models.models.len(),
        loaded_texture_count: models.textures.len(),
        loaded_mesh_section_count: models.section_count,
        warning_count: 0,
        error_count: 0,
    }
}
