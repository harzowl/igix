//! Incremental mission extraction state and typed task dispatch.

mod catalog;
mod seen_ids;
mod terrain_tables;

use igix_qvm::RecordedCall;
use seen_ids::SeenIds;

use crate::effects::{MineFieldRecord, RainEffectRecord, SmokeRecord};
use crate::environment::{
    FlatSky, FlatSkyLayer, HeightMapTask, TerrainDiscardTask, TerrainLightMapTask, TextureModifier,
};
use crate::error::{MissionError, MissionErrorKind};
use crate::extractor::{
    MissionData, MissionEffectData, MissionEnvironmentData, MissionLodData, MissionManifest,
    MissionModelData, MissionStaticData, MissionSummaryData, MissionWorldData, RawTask,
};
use crate::lighting::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightmapInfoRecord, MipMapControlRecord,
};
use crate::lod::{LodSettingsRecord, ModelLodSettingsRecord};
use crate::patrol::{HumanAiRecord, PatrolPathCommandRecord, PatrolPathRecord};
use crate::placements::{Building, Door, EditRigidObj, HumanPlayerSpawn};
use crate::schema::{TaskDeclaration, TaskRegistration, missing_schema_field};
use crate::static_objects::{
    ExplodeObjectRecord, FenceRecord, SecurityCameraRecord, SplineObjRecord,
    SplineObjWaypointRecord, StaticModelRecord, SwitchRecord, TerminalRecord, TrainRecord,
    WireRecord,
};
use crate::task_type::TaskType;
use crate::terrain::TerrainTables;
use crate::value::{TaskHeader, value_int, value_string};

/// Mission builder manifest, declarations, tasks, failure and terrain tables.
#[derive(Debug, Default)]
pub(crate) struct BuilderCore {
    /// Confirmed manifest metadata with pending raw fields once defined.
    pub(crate) manifest: Option<MissionManifest>,

    /// Parsed declaration metadata validated during callback handling.
    pub(crate) declarations: Vec<TaskDeclaration>,

    /// First domain error raised by a native mission callback.
    pub(crate) failure: Option<MissionError>,

    /// Every lossless Task_New record in recording order.
    pub(crate) raw_tasks: Vec<RawTask>,

    /// Duplicate identifier and table-index reservations.
    pub(in crate::builder) seen: SeenIds,

    /// Terrain tile-map and material tables.
    pub(crate) terrain: TerrainTables,
}

/// Mission builder building, rigid-object, door and human placement state.
#[derive(Debug, Default)]
pub(crate) struct BuilderPlacements {
    /// Typed Building projections in task order.
    pub(crate) buildings: Vec<Building>,

    /// Typed EditRigidObj projections in task order.
    pub(crate) rigid_objects: Vec<EditRigidObj>,

    /// Typed Door projections in task order.
    pub(crate) doors: Vec<Door>,

    /// Typed HumanPlayer projections in task order.
    pub(crate) human_players: Vec<HumanPlayerSpawn>,
}

/// Mission builder sky, terrain modifier, height-map, discard and lightmap task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderEnvironment {
    /// Typed FlatSky projections in task order.
    pub(crate) flat_skies: Vec<FlatSky>,

    /// Typed FlatSkyLayer projections in task order.
    pub(crate) flat_sky_layers: Vec<FlatSkyLayer>,

    /// Typed TextureModifier projections in task order.
    pub(crate) texture_modifiers: Vec<TextureModifier>,

    /// Typed HeightMap projections in task order.
    pub(crate) height_maps: Vec<HeightMapTask>,

    /// Typed DiscardTerrain projections in task order.
    pub(crate) terrain_discards: Vec<TerrainDiscardTask>,

    /// Typed TerrainLightMap projections in task order.
    pub(crate) terrain_light_maps: Vec<TerrainLightMapTask>,
}

/// Mission builder global, directional, keyframe and lightmap-info task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderLighting {
    /// Typed GlobalLight projections in task order.
    pub(crate) global_lights: Vec<GlobalLightRecord>,

    /// Typed Dirlight projections in task order.
    pub(crate) dir_lights: Vec<DirlightRecord>,

    /// Typed GlobalLightKeyframe projections in task order.
    pub(crate) global_light_keyframes: Vec<GlobalLightKeyframeRecord>,

    /// Typed DirlightKeyframe projections in task order.
    pub(crate) dir_light_keyframes: Vec<DirlightKeyframeRecord>,

    /// Typed LightmapInfo projections in task order.
    pub(crate) lightmap_infos: Vec<LightmapInfoRecord>,

    /// Typed MipMapControl projections in task order.
    pub(crate) mipmap_controls: Vec<MipMapControlRecord>,
}

/// Mission builder LOD scale and per-model explicit distance task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderLod {
    /// Typed LODSettings projections in task order.
    pub(crate) lod_settings: Vec<LodSettingsRecord>,

    /// Typed ModelLODSettings projections in task order.
    pub(crate) model_lod_settings: Vec<ModelLodSettingsRecord>,
}

/// Mission builder fence, wire, switch, terminal and explodable task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderStaticObjects {
    /// Typed Fence projections in task order.
    pub(crate) fences: Vec<FenceRecord>,

    /// Typed Wire projections in task order.
    pub(crate) wires: Vec<WireRecord>,

    /// Typed Switch projections in task order.
    pub(crate) switches: Vec<SwitchRecord>,

    /// Typed Terminal projections in task order.
    pub(crate) terminals: Vec<TerminalRecord>,

    /// Typed ExplodeObject projections in task order.
    pub(crate) explode_objects: Vec<ExplodeObjectRecord>,
}

/// Mission builder smoke, rain, mine-field, security-camera and spline task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderEffects {
    /// Typed Smoke emitter projections in task order.
    pub(crate) smoke_effects: Vec<SmokeRecord>,

    /// Typed RainEffect weather projections in task order.
    pub(crate) rain_effects: Vec<RainEffectRecord>,

    /// Typed MineField projections in task order.
    pub(crate) mine_fields: Vec<MineFieldRecord>,

    /// Typed SCamera projections in task order.
    pub(crate) security_cameras: Vec<SecurityCameraRecord>,

    /// Typed SplineObj projections in task order.
    pub(crate) spline_objects: Vec<SplineObjRecord>,

    /// Typed SplineObjWaypoint projections in task order.
    pub(crate) spline_waypoints: Vec<SplineObjWaypointRecord>,
}

/// Mission builder static-model, train, patrol and human-AI task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderModels {
    /// Typed additional static model-family placements in task order.
    pub(crate) static_models: Vec<StaticModelRecord>,

    /// Typed `Train` placements in task order.
    pub(crate) trains: Vec<TrainRecord>,

    /// Typed patrol path containers in task order.
    pub(crate) patrol_paths: Vec<PatrolPathRecord>,

    /// Typed patrol path commands in task order.
    pub(crate) patrol_commands: Vec<PatrolPathCommandRecord>,

    /// Typed human AI records in task order.
    pub(crate) human_ai: Vec<HumanAiRecord>,
}

/// Mission builder gun, ammo and pickup task state.
#[derive(Debug, Default)]
pub(crate) struct BuilderWeapons {
    /// Typed gun attachment records in task order.
    pub(crate) guns: Vec<crate::GunRecord>,

    /// Typed ammo reserve records in task order.
    pub(crate) add_ammo: Vec<crate::AddAmmoRecord>,

    /// Typed gun pickup records in task order.
    pub(crate) gun_pickups: Vec<crate::GunPickupRecord>,

    /// Typed ammo pickup records in task order.
    pub(crate) ammo_pickups: Vec<crate::AmmoPickupRecord>,
}

/// Mission builder unknown task and declaration type state.
#[derive(Debug, Default)]
pub(crate) struct BuilderUnknowns {
    /// Distinct observed Task_New type names outside the taxonomy.
    pub(crate) unknown_task_types: Vec<String>,

    /// Distinct declared task type names outside the taxonomy.
    pub(crate) unknown_declaration_types: Vec<String>,
}

/// Incremental extractor state collecting typed projections and raw records.
#[derive(Debug, Default)]
pub(crate) struct Builder {
    /// Mission builder manifest, declarations, tasks, failure and terrain tables.
    pub(crate) core: BuilderCore,

    /// Mission builder building, rigid-object, door and human placement state.
    pub(crate) placements: BuilderPlacements,

    /// Mission builder sky, terrain modifier, height-map, discard and lightmap task state.
    pub(crate) environment: BuilderEnvironment,

    /// Mission builder global, directional, keyframe and lightmap-info task state.
    pub(crate) lighting: BuilderLighting,

    /// Mission builder fence, wire, switch, terminal and explodable task state.
    pub(crate) static_objects: BuilderStaticObjects,

    /// Mission builder smoke, rain, mine-field, security-camera and spline task state.
    pub(crate) effects: BuilderEffects,

    /// Mission builder static-model, train, patrol and human-AI task state.
    pub(crate) models: BuilderModels,

    /// Mission builder gun, ammo and pickup task state.
    pub(crate) weapons: BuilderWeapons,

    /// Mission builder LOD scale and per-model distance task state.
    pub(crate) lod: BuilderLod,

    /// Mission builder unknown task and declaration type state.
    pub(crate) unknowns: BuilderUnknowns,
}

impl Builder {
    /// Creates empty extraction state ready for native callback updates.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Records one domain failure without overwriting an earlier one.
    pub(crate) fn record_failure(&mut self, error: MissionError) {
        if self.core.failure.is_none() {
            self.core.failure = Some(error);
        }
    }

    /// Takes the first recorded failure for loader reporting.
    pub(crate) fn take_pending_failure(&mut self) -> Option<MissionError> {
        self.core.failure.take()
    }

    /// Returns the confirmed mission manifest when already defined.
    pub(crate) fn manifest(&self) -> Option<&MissionManifest> {
        self.core.manifest.as_ref()
    }

    /// Handles one `DefineMission` callback into builder state.
    pub(crate) fn set_manifest(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let manifest = MissionManifest::parse_define(call)?;

        if self.core.manifest.is_some() {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateMissionDefinition,
                &call.script,
                call.pc,
                "second DefineMission callback recorded",
            ));
        }

        self.core.manifest = Some(manifest);

        Ok(())
    }

    /// Handles one `Task_DeclareParameters` callback into builder state.
    pub(crate) fn add_declaration(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let declaration = TaskDeclaration::parse(call)?;

        if declaration.task_type().is_none() {
            record_unknown(
                &mut self.unknowns.unknown_declaration_types,
                &declaration.type_name,
            );
        }

        self.core.declarations.push(declaration);

        Ok(())
    }

    /// Finalizes the global LOD script into extracted model distance records.
    pub(crate) fn finish_model_lod_settings(
        mut self,
    ) -> Result<Vec<ModelLodSettingsRecord>, MissionError> {
        if let Some(error) = self.take_pending_failure() {
            return Err(error);
        }

        Ok(self.lod.model_lod_settings)
    }

    /// Processes one call for compatibility helpers and native callback state.
    pub(crate) fn add_call(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        match call.name.as_str() {
            "DefineMission" => self.set_manifest(call),
            "Task_DeclareParameters" => self.add_declaration(call),
            "Task_New" => self.add_task(call),
            "CreateTerrainTileMap" => self.add_tile_map(call),
            "CreateTerrainMaterial" => self.add_material(call),
            _ => Ok(()),
        }
    }

    /// Finalizes the collected extraction state and requires a manifest.
    pub(crate) fn finish(mut self) -> Result<MissionData, MissionError> {
        if let Some(error) = self.take_pending_failure() {
            return Err(error);
        }

        let manifest = self.core.manifest.take().ok_or_else(|| {
            MissionError::without_offset(
                MissionErrorKind::MissingMissionDefinition,
                "bootstrap",
                "no DefineMission callback recorded",
            )
        })?;

        Ok(MissionData {
            world_state: MissionWorldData {
                manifest,
                declarations: self.core.declarations,
                raw_tasks: self.core.raw_tasks,
                buildings: self.placements.buildings,
                rigid_objects: self.placements.rigid_objects,
                doors: self.placements.doors,
                human_players: self.placements.human_players,
                terrain: self.core.terrain,
                flat_skies: self.environment.flat_skies,
            },
            environment_state: MissionEnvironmentData {
                flat_sky_layers: self.environment.flat_sky_layers,
                texture_modifiers: self.environment.texture_modifiers,
                height_maps: self.environment.height_maps,
                terrain_discards: self.environment.terrain_discards,
                terrain_light_maps: self.environment.terrain_light_maps,
                global_lights: self.lighting.global_lights,
                dir_lights: self.lighting.dir_lights,
                mipmap_control: self.lighting.mipmap_controls.into_iter().last(),
            },
            lod_state: MissionLodData {
                lod_settings: self.lod.lod_settings.into_iter().last(),
                model_lod_settings: self.lod.model_lod_settings,
            },
            static_state: MissionStaticData {
                global_light_keyframes: self.lighting.global_light_keyframes,
                dir_light_keyframes: self.lighting.dir_light_keyframes,
                lightmap_infos: self.lighting.lightmap_infos,
                fences: self.static_objects.fences,
                wires: self.static_objects.wires,
                switches: self.static_objects.switches,
                terminals: self.static_objects.terminals,
            },
            effect_state: MissionEffectData {
                explode_objects: self.static_objects.explode_objects,
                smoke_effects: self.effects.smoke_effects,
                rain_effects: self.effects.rain_effects,
                mine_fields: self.effects.mine_fields,
                security_cameras: self.effects.security_cameras,
                spline_objects: self.effects.spline_objects,
                spline_waypoints: self.effects.spline_waypoints,
            },
            model_state: MissionModelData {
                static_models: self.models.static_models,
                trains: self.models.trains,
                patrol_paths: self.models.patrol_paths,
                patrol_commands: self.models.patrol_commands,
                human_ai: self.models.human_ai,
                guns: self.weapons.guns,
                add_ammo: self.weapons.add_ammo,
            },
            summary_state: MissionSummaryData {
                gun_pickups: self.weapons.gun_pickups,
                ammo_pickups: self.weapons.ammo_pickups,
                ai_graph_tasks: Vec::new(),
                ai_graphs: Vec::new(),
                unknown_task_types: self.unknowns.unknown_task_types,
                unknown_declaration_types: self.unknowns.unknown_declaration_types,
            },
        })
    }

    /// Parses one Task_New, retains its raw record and runs its registered extractor.
    pub(crate) fn add_task(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let parsed_header = task_header(call)?;
        let task_id = parsed_header.task_id;
        let type_name = parsed_header.type_name;
        let script_name = parsed_header.script_name;

        self.core.seen.reserve_task_id(task_id, call)?;

        let task_type = TaskType::from_name(&type_name);

        if let Some(task_type) = task_type {
            let available = call.arguments.len().saturating_sub(3);

            if let Some(field) = missing_schema_field(task_type, available) {
                return Err(MissionError::at(
                    MissionErrorKind::MalformedCallback,
                    &call.script,
                    call.pc,
                    format!("{type_name} fields end before '{field}'"),
                ));
            }
        } else {
            record_unknown(&mut self.unknowns.unknown_task_types, &type_name);
        }

        let raw_task_index = self.core.raw_tasks.len();
        let header = TaskHeader {
            raw_task_index,
            task_id,
            script_name: script_name.clone(),
        };

        self.core.raw_tasks.push(RawTask {
            script: call.script.clone(),
            pc: call.pc,
            task_id,
            type_name,
            script_name,
            arguments: call.arguments.clone(),
        });

        if let Some(task_type) = task_type
            && let Some(registration) = TaskRegistration::for_type(task_type)
        {
            registration.extract(call, header, task_type, self)?;
        }

        Ok(())
    }
}

/// Records one distinct unknown name without duplicating repeated observations.
fn record_unknown(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|existing| existing == name) {
        names.push(name.to_owned());
    }
}

/// Validated Task_New header arguments: id, type name and script name.
struct TaskNewHeader {
    /// Task instance identifier supplied as the first argument.
    task_id: i32,

    /// Task type name supplied as the second argument.
    type_name: String,

    /// Script task instance name supplied as the third argument.
    script_name: String,
}

/// Validates and returns Task_New header arguments: id, type name, script name.
fn task_header(call: &RecordedCall) -> Result<TaskNewHeader, MissionError> {
    if call.arguments.len() < 3 {
        return Err(MissionError::at(
            MissionErrorKind::InvalidTaskRecord,
            &call.script,
            call.pc,
            format!(
                "Task_New requires id, type and script name arguments, found {}",
                call.arguments.len()
            ),
        ));
    }

    let task_id = value_int(&call.arguments[0], &call.script, call.pc, "Task_New.id")?;
    let type_name = value_string(&call.arguments[1], &call.script, call.pc, "Task_New.type")?;
    let script_name = value_string(&call.arguments[2], &call.script, call.pc, "Task_New.name")?;

    Ok(TaskNewHeader {
        task_id,
        type_name,
        script_name,
    })
}
