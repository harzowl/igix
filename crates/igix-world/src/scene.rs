//! End-to-end static world assembly from mission data and retail resources.

mod scene_bundle;

use igix_assets::{DataRoot, ResourceStore};
use igix_core::{EnginePosition, RawPosition, RenderPosition};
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
    ActorModelBounds, WorldCore, WorldGeometry, WorldLoaded, WorldPresentation, WorldSky,
    WorldStatic, WorldStats, WorldTerrain, WorldTerrainSummary,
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

    /// Collects loaded model magic vertices keyed by model stem.
    ///
    /// Geometry models provide base model `MVTX` points when present. First-person
    /// view-model variants supply the unattached base weapon magic vertices for
    /// weapon models that are only loaded by the HumanView cycle.
    #[must_use]
    pub fn model_magic_vertices(&self) -> std::collections::BTreeMap<String, Vec<RenderPosition>> {
        let mut vertices = std::collections::BTreeMap::new();

        for model in &self.geometry.models {
            vertices.insert(model.model_name.clone(), model.magic_vertices.clone());
        }

        for variant in &self.presentation.view_model.variants {
            if !vertices.contains_key(&variant.weapon.model_name)
                && let Some(points) = variant.weapon_base_magic_vertices()
            {
                vertices.insert(variant.weapon.model_name.clone(), points.to_vec());
            }
        }

        vertices
    }

    /// Resolves loaded character-model collision spheres for gameplay actors.
    ///
    /// Each sphere is derived from the loaded soldier model's local bounds,
    /// projected through the grounded placement transform and expressed as an
    /// offset from the agent's authored mission position.
    pub fn actor_collision_bounds(&self) -> Result<Vec<ActorModelBounds>, WorldError> {
        let mut bounds = Vec::new();
        let mut seen = std::collections::BTreeSet::new();

        for placement in &self.geometry.placements {
            if !is_actor_placement(placement.kind)
                || !placement.attachment_path.is_empty()
                || !seen.insert(placement.raw_task_index)
            {
                continue;
            }

            let model = self
                .geometry
                .models
                .get(placement.mesh_index)
                .ok_or_else(|| {
                    WorldError::context(
                        crate::error::WorldErrorKind::InvalidScene,
                        placement.model_name.as_str(),
                        "actor placement references a missing model mesh",
                    )
                })?;

            bounds.push(actor_model_bounds(
                placement,
                model,
                self.geometry.origin_engine,
            )?);
        }

        Ok(bounds)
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
        )?;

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

/// Derives one actor collision sphere from a loaded placement and model mesh.
fn actor_model_bounds(
    placement: &ModelPlacement,
    model: &ModelMesh,
    origin_engine: EnginePosition,
) -> Result<ActorModelBounds, WorldError> {
    let local = model.bounds.ok_or_else(|| {
        WorldError::context(
            crate::error::WorldErrorKind::InvalidScene,
            model.model_name.as_str(),
            "actor model has no bounds for collision queries",
        )
    })?;
    let center = placement.transform.transform_point(local.center());
    let half = local.half_extents();
    let radius = (half.x * half.x + half.y * half.y + half.z * half.z).sqrt();
    let finite = center.x.is_finite()
        && center.y.is_finite()
        && center.z.is_finite()
        && radius.is_finite()
        && radius > 0.0;

    if !finite {
        return Err(WorldError::context(
            crate::error::WorldErrorKind::InvalidScene,
            model.model_name.as_str(),
            "actor model bounds are not finite and positive",
        ));
    }

    let reference = placement.source_position.to_engine().rebase(origin_engine);

    Ok(ActorModelBounds {
        raw_task_index: placement.raw_task_index,
        center_offset: RenderPosition {
            x: center.x - reference.x,
            y: center.y - reference.y,
            z: center.z - reference.z,
        },
        radius,
    })
}

/// Reports whether one static placement category is a gameplay actor.
fn is_actor_placement(kind: crate::model::PlacementKind) -> bool {
    matches!(
        kind,
        crate::model::PlacementKind::HumanSoldier
            | crate::model::PlacementKind::HumanSoldierFemale
            | crate::model::PlacementKind::HumanSoldierRpg
    )
}

/// Finalizes HUD, statistics and owned scene fields from assembled parts.
fn assemble_scene(root: &DataRoot, mission: &MissionData, parts: WorldSceneAssembly) -> WorldScene {
    let stats = assembly_stats(mission, &parts);
    let overlays = crate::hud::SceneOverlays::load(root);
    let presentation_objects = parts.models.presentation_objects.clone();
    let effect_models = parts.models.effect_models.clone();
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
        crate::model::load_view_model(store, catalog, &mut models.textures, definitions, magic)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::WorldErrorKind;
    use crate::geometry::{AxisAlignedBounds, SceneTransform};
    use crate::model::PlacementKind;

    /// Builds one synthetic soldier mesh with optional local bounds.
    fn actor_mesh(bounds: Option<AxisAlignedBounds>) -> ModelMesh {
        ModelMesh {
            model_name: "soldier".to_owned(),
            sections: Vec::new(),
            bounds,
            bounding_radius: 3.7,
            attachments: Vec::new(),
            magic_vertices: Vec::new(),
            collision_parts: Vec::new(),
        }
    }

    /// Builds one grounded soldier placement with authored raw source position.
    fn actor_placement() -> ModelPlacement {
        let bounds = AxisAlignedBounds {
            min: RenderPosition::new(0.0, 0.0, 0.0),
            max: RenderPosition::new(6.0, 8.0, 10.0),
        };

        ModelPlacement {
            kind: PlacementKind::HumanSoldier,
            model_name: "soldier".to_owned(),
            mesh_index: 0,
            raw_task_index: 7,
            model_instance_index: 0,
            local_radius: 3.7,
            lightmap: None,
            baked_vertex_colours: None,
            attachment_path: Vec::new(),
            transform: SceneTransform::from_translation(RenderPosition::new(10.0, 2.0, -3.0)),
            source_position: RawPosition {
                x: 10.0 * 4096.0,
                y: 3.0 * 4096.0,
                z: 0.0,
            },
            render_bounds: bounds,
        }
    }

    #[test]
    fn actor_bounds_use_loaded_bounds_and_grounded_reference() {
        let placement = actor_placement();
        let bounds = AxisAlignedBounds {
            min: RenderPosition::new(0.0, 0.0, 0.0),
            max: RenderPosition::new(2.0, 4.0, 6.0),
        };
        let mesh = actor_mesh(Some(bounds));
        let resolved = actor_model_bounds(
            &placement,
            &mesh,
            EnginePosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        )
        .expect("actor bounds");

        assert_eq!(resolved.raw_task_index, 7);
        assert!((resolved.center_offset.x - 1.0).abs() < 1.0e-6);
        assert!((resolved.center_offset.y - 4.0).abs() < 1.0e-6);
        assert!((resolved.center_offset.z - 3.0).abs() < 1.0e-6);
        assert!((resolved.radius - 14.0_f32.sqrt()).abs() < 1.0e-6);
    }

    #[test]
    fn actor_bounds_fail_closed_without_loaded_mesh_bounds() {
        let error = actor_model_bounds(
            &actor_placement(),
            &actor_mesh(None),
            EnginePosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        )
        .expect_err("missing actor bounds must fail closed");

        assert_eq!(error.kind(), WorldErrorKind::InvalidScene);
        assert_eq!(error.input(), "soldier");
        assert!(error.reason().contains("no bounds"));
    }
}
