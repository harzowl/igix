//! End-to-end static world assembly from mission data and retail resources.

mod scene_bundle;

use igix_assets::{DataRoot, ResourceStore};
use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, MissionManifest};

use crate::error::WorldError;
use crate::geometry::{ProvisionalMarker, SceneTransform};
use crate::lighting::LightingScene;
use crate::mipmap::MipmapScene;
use crate::model::{ModelMesh, ModelPlacement, MtpCatalog};
use crate::scene_markers::PROVISIONAL_MARKERS;
use crate::scene_mission::WorldSceneMission;
use crate::sky::SkyScene;
use crate::spawn::{PlayerSpawn, SpawnAnchor};
use crate::terrain::{TerrainLoad, TerrainScene, TerrainSource};
use crate::texture::SceneTexture;
use scene_bundle::{WorldModelBundle, WorldResources, WorldSceneAssembly};

mod records;

pub use records::{
    WorldCore, WorldGeometry, WorldLoaded, WorldPresentation, WorldSky, WorldStatic, WorldStats,
    WorldTerrain, WorldTerrainSummary,
};

/// Complete Bevy-free static scene for one mission.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldScene {
    /// World manifest, origin, spawn, model and terrain geometry inputs.
    pub geometry: WorldGeometry,

    /// World sky, lighting, statistics, dynamics, HUD and presentation inputs.
    pub presentation: WorldPresentation,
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
        SceneTransform::from_translation(self.geometry.spawn.render_position)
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
        let level_path = &mission.world_state.manifest.level_resource_path;
        let mut anchor = SpawnAnchor::build(mission)?;
        let lighting = LightingScene::build(mission);
        let mipmap = MipmapScene::build(mission)?;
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
            mission,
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
                mipmap,
                dynamics,
                view_model: bundle.view_model,
                effect_art: extras.effect_art,
            },
        ))
    }
}

/// Finalizes HUD, statistics and owned scene fields from assembled parts.
fn assemble_scene(root: &DataRoot, mission: &MissionData, parts: WorldSceneAssembly) -> WorldScene {
    let stats = assembly_stats(mission, &parts);
    let overlays = crate::hud::SceneOverlays::load(root);
    let presentation_objects = parts.models.presentation_objects.clone();
    let (lod, effect_models) = (parts.models.lod.clone(), parts.models.effect_models.clone());
    let WorldSceneAssembly {
        spawn,
        origin_raw,
        origin_engine,
        models,
        terrain,
        lightmaps,
        sky,
        lighting,
        mipmap,
        dynamics,
        view_model,
        effect_art,
    } = parts;
    let geometry = assemble_scene_geometry(
        mission,
        origin_raw,
        origin_engine,
        spawn,
        models,
        terrain,
        lightmaps,
    );
    let presentation = WorldPresentation {
        sky,
        lighting,
        mipmap,
        lod,
        effect_models,
        stats,
        dynamics,
        hud: overlays.hud,
        presentation_objects,
        cursor: overlays.cursor,
        view_model,
        effect_art,
    };

    WorldScene {
        geometry,
        presentation,
    }
}

/// Aggregates structural world statistics from assembled parts.
fn assembly_stats(mission: &MissionData, parts: &WorldSceneAssembly) -> crate::WorldStats {
    crate::stats::assemble_stats(
        mission,
        &parts.terrain.stats,
        &parts.terrain.textures,
        &parts.models,
        &parts.sky,
        parts.lightmaps.len(),
    )
}

/// Builds scene geometry fields from assembled model, terrain and lightmap loads.
fn assemble_scene_geometry(
    mission: &MissionData,
    origin_raw: RawPosition,
    origin_engine: EnginePosition,
    spawn: PlayerSpawn,
    models: crate::model::ModelLoad,
    terrain: TerrainLoad,
    lightmaps: Vec<SceneTexture>,
) -> WorldGeometry {
    WorldGeometry {
        manifest: mission.world_state.manifest.clone(),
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
    mission: &MissionData,
    models: &mut crate::model::ModelLoad,
    terrain: &crate::terrain::TerrainLoad,
    lighting: &LightingScene,
    spawn: &mut PlayerSpawn,
    origin_raw: RawPosition,
    origin_engine: EnginePosition,
) {
    crate::baked_light::bind_presentation_lightmaps(models);
    crate::baked_light::finish_model_lighting(
        mission,
        models,
        terrain,
        lighting,
        origin_raw,
        origin_engine,
    );
    spawn.ground(&models.placements, &models.models, &terrain.scene);
}

/// Builds the mounted archives and model-to-texture catalog for one mission.
fn open_world_resources(
    root: &DataRoot,
    mission: &MissionData,
) -> Result<WorldResources, WorldError> {
    let level_path = &mission.world_state.manifest.level_resource_path;
    let common_path = &mission.world_state.manifest.common_resource_path;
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
