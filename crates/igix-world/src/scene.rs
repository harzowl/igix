//! End-to-end static world assembly from mission data and retail resources.

use igix_assets::{DataRoot, ResourceStore};
use igix_core::{EnginePosition, MissionPath, RawPosition};
use igix_mission::{MissionData, MissionManifest};

use crate::error::WorldError;
use crate::geometry::{ProvisionalMarker, SceneTransform};
use crate::lighting::{LightingScene, build_lighting};
use crate::model::{ModelMesh, ModelPlacement, MtpCatalog, load_models, load_mtp_catalog};
use crate::scene_markers::PROVISIONAL_MARKERS;
use crate::sky::{SkyScene, build_sky};
use crate::spawn::{PlayerSpawn, build_spawn};
use crate::terrain::{TerrainScene, TerrainSource, load_terrain};
use crate::texture::SceneTexture;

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

    /// Decoded status-screen HUD sprites for the gameplay overlay.
    pub hud: crate::HudScene,

    /// Selectable object model variants grouped by owning raw task index.
    pub presentation_objects: Vec<crate::PresentationObjectPlacement>,

    /// Decoded retail pointer sprite for the software game cursor.
    pub cursor: crate::CursorScene,

    /// Decoded first-person hand and weapon view-model meshes.
    pub view_model: crate::ViewModelScene,

    /// Decoded authored effect sprites, decals and snow art.
    pub effect_art: crate::EffectArtScene,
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
        SceneTransform::from_translation(self.spawn.render_position)
    }
}

/// Loads a mission through bootstrap extraction and assembles its static world.
pub fn load_world(root: &DataRoot, mission: &MissionPath) -> Result<WorldScene, WorldError> {
    let data = igix_mission::load_mission(root, mission)
        .map_err(|error| WorldError::from_mission(&error))?;

    build_world(root, &data)
}

/// Build outputs collected before final scene assembly.
struct WorldSceneAssembly {
    /// Player spawn and camera pose.
    spawn: PlayerSpawn,

    /// Render-local origin raw coordinates.
    origin_raw: RawPosition,

    /// Engine-space spawn origin.
    origin_engine: EnginePosition,

    /// Loaded model meshes, placements and textures.
    models: crate::model::ModelLoad,

    /// Loaded terrain scene and collision source.
    terrain: crate::terrain::TerrainLoad,

    /// Decoded object lightmap page textures.
    lightmaps: Vec<SceneTexture>,

    /// Loaded sky scene.
    sky: SkyScene,

    /// Mission-start lighting values.
    lighting: LightingScene,

    /// Runtime dynamics sampled by the renderer.
    dynamics: crate::dynamics::SceneDynamics,

    /// First-person view-model meshes.
    view_model: crate::ViewModelScene,

    /// Decoded authored effect art.
    effect_art: crate::EffectArtScene,
}

/// Finalizes HUD, statistics and owned scene fields from assembled parts.
fn assemble_scene(root: &DataRoot, mission: &MissionData, parts: WorldSceneAssembly) -> WorldScene {
    let WorldSceneAssembly {
        spawn,
        origin_raw,
        origin_engine,
        models,
        terrain,
        lightmaps,
        sky,
        lighting,
        dynamics,
        view_model,
        effect_art,
    } = parts;
    let (hud, cursor) = crate::hud::load_scene_overlays(root);
    let presentation_objects = models.presentation_objects.clone();
    let stats = crate::stats::assemble_stats(
        mission,
        &terrain.stats,
        &terrain.textures,
        &models,
        &sky,
        lightmaps.len(),
    );

    WorldScene {
        manifest: mission.manifest.clone(),
        origin_raw,
        origin_engine,
        spawn,
        models: models.models,
        placements: models.placements,
        model_textures: models.textures,
        terrain: terrain.scene,
        terrain_source: terrain.source,
        terrain_textures: terrain.textures.atlas,
        lightmap_textures: terrain.textures.lightmaps,
        object_lightmap_textures: lightmaps,
        sky,
        lighting,
        stats,
        dynamics,
        hud,
        presentation_objects,
        cursor,
        view_model,
        effect_art,
    }
}

/// Loaded models, first-person view model and object lightmaps for one mission.
type WorldModelBundle = (
    crate::model::ModelLoad,
    crate::ViewModelScene,
    Vec<SceneTexture>,
);

/// Loads world models, view-model geometry and placement lightmap bindings.
fn load_world_models(
    mission: &MissionData,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    origin_engine: EnginePosition,
    magic: &[igix_mission::MagicObjectDefinition],
    definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
) -> Result<WorldModelBundle, WorldError> {
    let mut models = load_models(mission, store, catalog, origin_engine, magic, definitions)?;
    let view_model =
        crate::model::load_view_model(store, catalog, &mut models.textures, definitions)?;
    let lightmaps = load_placement_lightmaps(mission, store, catalog, magic, &mut models)?;

    Ok((models, view_model, lightmaps))
}

/// Binds presentation lightmaps, bakes lighting and grounds the player spawn.
fn finalize_world_models(
    models: &mut crate::model::ModelLoad,
    terrain: &crate::terrain::TerrainLoad,
    lighting: &LightingScene,
    spawn: &mut PlayerSpawn,
    origin_raw: RawPosition,
    origin_engine: EnginePosition,
) {
    crate::baked_light::bind_presentation_lightmaps(models);
    crate::baked_light::finish_model_lighting(models, terrain, lighting, origin_raw, origin_engine);
    crate::spawn::ground_spawn(spawn, &models.placements, &models.models, &terrain.scene);
}

/// Assembles a static world scene from already-extracted mission records.
pub fn build_world(root: &DataRoot, mission: &MissionData) -> Result<WorldScene, WorldError> {
    let (store, catalog) = open_world_resources(root, mission)?;
    let level_path = &mission.manifest.level_resource_path;
    let (origin_raw, origin_engine, mut spawn) = build_spawn(mission)?;
    let (lighting, sky) = (build_lighting(mission), build_sky(mission, &store)?);
    let (magic, gameplay_definitions, effect_art) = crate::effect_art::load_world_extras(root)?;
    let (mut models, view_model, lightmaps) = load_world_models(
        mission,
        &store,
        &catalog,
        origin_engine,
        &magic,
        gameplay_definitions.as_ref(),
    )?;
    let terrain = load_terrain(
        mission,
        &store,
        level_path,
        origin_raw,
        spawn.render_position,
        &lighting.terrain_palette,
    )?;

    finalize_world_models(
        &mut models,
        &terrain,
        &lighting,
        &mut spawn,
        origin_raw,
        origin_engine,
    );

    let dynamics = crate::dynamics::build_dynamics(
        mission,
        &models,
        &models.placements,
        origin_engine,
        gameplay_definitions.as_ref(),
    );

    Ok(assemble_scene(
        root,
        mission,
        WorldSceneAssembly {
            spawn,
            origin_raw,
            origin_engine,
            models,
            terrain,
            lightmaps,
            sky,
            lighting,
            dynamics,
            view_model,
            effect_art,
        },
    ))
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
    magic: &[igix_mission::MagicObjectDefinition],
    models: &mut crate::model::ModelLoad,
) -> Result<Vec<SceneTexture>, WorldError> {
    let lightmaps = crate::object_lightmap::load_object_lightmaps(
        mission,
        store,
        catalog,
        magic,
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
