//! End-to-end static world assembly from mission data and retail resources.

mod scene_bundle;

use igix_assets::{DataRoot, ResourceStore};
use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, MissionManifest};

use crate::error::WorldError;
use crate::geometry::{ProvisionalMarker, SceneTransform};
use crate::lighting::LightingScene;
use crate::model::{ModelMesh, ModelPlacement, MtpCatalog};
use crate::scene_markers::PROVISIONAL_MARKERS;
use crate::scene_mission::WorldSceneMission;
use crate::sky::SkyScene;
use crate::spawn::{PlayerSpawn, SpawnAnchor};
use crate::terrain::{TerrainLoad, TerrainScene, TerrainSource};
use crate::texture::SceneTexture;
use scene_bundle::{WorldModelBundle, WorldResources, WorldSceneAssembly};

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

#[bon::bon]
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

    /// Assembles a static world scene from a mission path or extracted records.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn assemble<'a>(
        root: &DataRoot,

        #[builder(into)] mission: WorldSceneMission<'a>,
    ) -> Result<Self, WorldError> {
        let loaded;
        let mission = match mission {
            WorldSceneMission::Path { path } => {
                loaded = MissionData::builder()
                    .root(root)
                    .mission(path)
                    .build()
                    .map_err(|error| WorldError::from_mission(&error))?;

                &loaded
            }
            WorldSceneMission::Data { data } => data,
        };
        let resources = open_world_resources(root, mission)?;
        let level_path = &mission.manifest.level_resource_path;
        let mut anchor = SpawnAnchor::build(mission)?;
        let lighting = LightingScene::build(mission);
        let sky = SkyScene::build(mission, &resources.store)?;
        let extras = crate::effect_art::WorldExtras::load(root)?;
        let mut bundle = load_world_models(
            mission,
            &resources.store,
            &resources.catalog,
            anchor.origin_engine,
            &extras.magic,
            extras.gameplay_definitions.as_ref(),
        )?;
        let terrain = TerrainLoad::load(
            mission,
            &resources.store,
            level_path,
            anchor.origin_raw,
            anchor.spawn.render_position,
            &lighting.terrain_palette,
        )?;

        finalize_world_models(
            &mut bundle.models,
            &terrain,
            &lighting,
            &mut anchor.spawn,
            anchor.origin_raw,
            anchor.origin_engine,
        );

        let dynamics = crate::SceneDynamics::build(
            mission,
            &bundle.models,
            &bundle.models.placements,
            anchor.origin_engine,
            extras.gameplay_definitions.as_ref(),
        );

        Ok(assemble_scene(
            root,
            mission,
            WorldSceneAssembly {
                spawn: anchor.spawn,
                origin_raw: anchor.origin_raw,
                origin_engine: anchor.origin_engine,
                models: bundle.models,
                terrain,
                lightmaps: bundle.lightmaps,
                sky,
                lighting,
                dynamics,
                view_model: bundle.view_model,
                effect_art: extras.effect_art,
            },
        ))
    }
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
    let overlays = crate::hud::SceneOverlays::load(root);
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
        hud: overlays.hud,
        presentation_objects,
        cursor: overlays.cursor,
        view_model,
        effect_art,
    }
}

/// Loads world models, view-model geometry and placement lightmap bindings.
fn load_world_models(
    mission: &MissionData,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    origin_engine: EnginePosition,
    magic: &[igix_mission::MagicObjectDefinition],
    definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
) -> Result<WorldModelBundle, WorldError> {
    let mut models =
        crate::model::ModelLoad::load(mission, store, catalog, origin_engine, magic, definitions)?;
    let view_model =
        crate::model::load_view_model(store, catalog, &mut models.textures, definitions)?;
    let lightmaps = load_placement_lightmaps(mission, store, catalog, magic, &mut models)?;

    Ok(WorldModelBundle {
        models,
        view_model,
        lightmaps,
    })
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
    spawn.ground(&models.placements, &models.models, &terrain.scene);
}

/// Builds the mounted archives and model-to-texture catalog for one mission.
fn open_world_resources(
    root: &DataRoot,
    mission: &MissionData,
) -> Result<WorldResources, WorldError> {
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

    let catalog = MtpCatalog::load(
        &store,
        level_path,
        &level_package,
        common_path,
        &common_package,
    )?;

    Ok(WorldResources { store, catalog })
}

/// Loads object lightmaps and attaches bindings to matching placements.
fn load_placement_lightmaps(
    mission: &MissionData,
    store: &ResourceStore,
    catalog: &MtpCatalog,
    magic: &[igix_mission::MagicObjectDefinition],
    models: &mut crate::model::ModelLoad,
) -> Result<Vec<SceneTexture>, WorldError> {
    let lightmaps = crate::object_lightmap::ObjectLightmapLoad::load(
        mission,
        store,
        catalog,
        magic,
        &models.models,
        &models.placements,
    )?;

    for placement in &mut models.placements {
        let key = crate::object_lightmap::PlacementKey::from_placement(placement);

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
