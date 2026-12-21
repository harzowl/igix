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
use crate::extractor::{MissionData, MissionManifest, RawTask, parse_define_mission};
use crate::lighting::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightmapInfoRecord,
};
use crate::patrol::{HumanAiRecord, PatrolPathCommandRecord, PatrolPathRecord};
use crate::placements::{Building, Door, EditRigidObj, HumanPlayerSpawn};
use crate::schema::{TaskDeclaration, missing_schema_field, parse_declaration, task_registration};
use crate::static_objects::{
    ExplodeObjectRecord, FenceRecord, SecurityCameraRecord, SplineObjRecord,
    SplineObjWaypointRecord, StaticModelRecord, SwitchRecord, TerminalRecord, TrainRecord,
    WireRecord,
};
use crate::task_type::TaskType;
use crate::terrain::TerrainTables;
use crate::value::{TaskHeader, value_int, value_string};

/// Incremental extractor state collecting typed projections and raw records.
pub(crate) struct Builder {
    /// Confirmed manifest metadata with pending raw fields once defined.
    manifest: Option<MissionManifest>,

    /// Parsed declaration metadata validated during callback handling.
    declarations: Vec<TaskDeclaration>,

    /// First domain error raised by a native mission callback.
    failure: Option<MissionError>,

    /// Every lossless Task_New record in recording order.
    raw_tasks: Vec<RawTask>,

    /// Duplicate identifier and table-index reservations.
    seen: SeenIds,

    /// Typed Building projections in task order.
    pub(crate) buildings: Vec<Building>,

    /// Typed EditRigidObj projections in task order.
    pub(crate) rigid_objects: Vec<EditRigidObj>,

    /// Typed Door projections in task order.
    pub(crate) doors: Vec<Door>,

    /// Typed HumanPlayer projections in task order.
    pub(crate) human_players: Vec<HumanPlayerSpawn>,

    /// Terrain tile-map and material tables.
    terrain: TerrainTables,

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

    /// Typed gun attachment records in task order.
    pub(crate) guns: Vec<crate::GunRecord>,

    /// Typed ammo reserve records in task order.
    pub(crate) add_ammo: Vec<crate::AddAmmoRecord>,

    /// Typed gun pickup records in task order.
    pub(crate) gun_pickups: Vec<crate::GunPickupRecord>,

    /// Typed ammo pickup records in task order.
    pub(crate) ammo_pickups: Vec<crate::AmmoPickupRecord>,

    /// Distinct observed Task_New type names outside the taxonomy.
    pub(crate) unknown_task_types: Vec<String>,

    /// Distinct declared task type names outside the taxonomy.
    pub(crate) unknown_declaration_types: Vec<String>,
}

impl Builder {
    /// Creates empty extraction state ready for native callback updates.
    pub(crate) fn new() -> Self {
        Self {
            manifest: None,
            declarations: Vec::new(),
            failure: None,
            raw_tasks: Vec::new(),
            seen: SeenIds::default(),
            buildings: Vec::new(),
            rigid_objects: Vec::new(),
            doors: Vec::new(),
            human_players: Vec::new(),
            terrain: TerrainTables::default(),
            flat_skies: Vec::new(),
            flat_sky_layers: Vec::new(),
            texture_modifiers: Vec::new(),
            height_maps: Vec::new(),
            terrain_discards: Vec::new(),
            terrain_light_maps: Vec::new(),
            global_lights: Vec::new(),
            dir_lights: Vec::new(),
            global_light_keyframes: Vec::new(),
            dir_light_keyframes: Vec::new(),
            lightmap_infos: Vec::new(),
            fences: Vec::new(),
            wires: Vec::new(),
            switches: Vec::new(),
            terminals: Vec::new(),
            explode_objects: Vec::new(),
            smoke_effects: Vec::new(),
            rain_effects: Vec::new(),
            mine_fields: Vec::new(),
            security_cameras: Vec::new(),
            spline_objects: Vec::new(),
            spline_waypoints: Vec::new(),
            static_models: Vec::new(),
            trains: Vec::new(),
            patrol_paths: Vec::new(),
            patrol_commands: Vec::new(),
            human_ai: Vec::new(),
            guns: Vec::new(),
            add_ammo: Vec::new(),
            gun_pickups: Vec::new(),
            ammo_pickups: Vec::new(),
            unknown_task_types: Vec::new(),
            unknown_declaration_types: Vec::new(),
        }
    }

    /// Records one domain failure without overwriting an earlier one.
    pub(crate) fn record_failure(&mut self, error: MissionError) {
        if self.failure.is_none() {
            self.failure = Some(error);
        }
    }

    /// Takes the first recorded failure for loader reporting.
    pub(crate) fn take_pending_failure(&mut self) -> Option<MissionError> {
        self.failure.take()
    }

    /// Returns the confirmed mission manifest when already defined.
    pub(crate) fn manifest(&self) -> Option<&MissionManifest> {
        self.manifest.as_ref()
    }

    /// Handles one `DefineMission` callback into builder state.
    pub(crate) fn set_manifest(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let manifest = parse_define_mission(call)?;

        if self.manifest.is_some() {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateMissionDefinition,
                &call.script,
                call.pc,
                "second DefineMission callback recorded",
            ));
        }

        self.manifest = Some(manifest);

        Ok(())
    }

    /// Handles one `Task_DeclareParameters` callback into builder state.
    pub(crate) fn add_declaration(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let declaration = parse_declaration(call)?;

        if declaration.task_type().is_none() {
            record_unknown(&mut self.unknown_declaration_types, &declaration.type_name);
        }

        self.declarations.push(declaration);

        Ok(())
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

        let manifest = self.manifest.take().ok_or_else(|| {
            MissionError::without_offset(
                MissionErrorKind::MissingMissionDefinition,
                "bootstrap",
                "no DefineMission callback recorded",
            )
        })?;

        Ok(MissionData {
            manifest,
            declarations: self.declarations,
            raw_tasks: self.raw_tasks,
            buildings: self.buildings,
            rigid_objects: self.rigid_objects,
            doors: self.doors,
            human_players: self.human_players,
            terrain: self.terrain,
            flat_skies: self.flat_skies,
            flat_sky_layers: self.flat_sky_layers,
            texture_modifiers: self.texture_modifiers,
            height_maps: self.height_maps,
            terrain_discards: self.terrain_discards,
            terrain_light_maps: self.terrain_light_maps,
            global_lights: self.global_lights,
            dir_lights: self.dir_lights,
            global_light_keyframes: self.global_light_keyframes,
            dir_light_keyframes: self.dir_light_keyframes,
            lightmap_infos: self.lightmap_infos,
            fences: self.fences,
            wires: self.wires,
            switches: self.switches,
            terminals: self.terminals,
            explode_objects: self.explode_objects,
            smoke_effects: self.smoke_effects,
            rain_effects: self.rain_effects,
            mine_fields: self.mine_fields,
            security_cameras: self.security_cameras,
            spline_objects: self.spline_objects,
            spline_waypoints: self.spline_waypoints,
            static_models: self.static_models,
            trains: self.trains,
            patrol_paths: self.patrol_paths,
            patrol_commands: self.patrol_commands,
            human_ai: self.human_ai,
            guns: self.guns,
            add_ammo: self.add_ammo,
            gun_pickups: self.gun_pickups,
            ammo_pickups: self.ammo_pickups,
            ai_graph_tasks: Vec::new(),
            ai_graphs: Vec::new(),
            unknown_task_types: self.unknown_task_types,
            unknown_declaration_types: self.unknown_declaration_types,
        })
    }

    /// Parses one Task_New, retains its raw record and runs its registered extractor.
    pub(crate) fn add_task(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let parsed_header = task_header(call)?;
        let task_id = parsed_header.task_id;
        let type_name = parsed_header.type_name;
        let script_name = parsed_header.script_name;

        self.seen.reserve_task_id(task_id, call)?;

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
            record_unknown(&mut self.unknown_task_types, &type_name);
        }

        let raw_task_index = self.raw_tasks.len();
        let header = TaskHeader {
            raw_task_index,
            task_id,
            script_name: script_name.clone(),
        };

        self.raw_tasks.push(RawTask {
            script: call.script.clone(),
            pc: call.pc,
            task_id,
            type_name,
            script_name,
            arguments: call.arguments.clone(),
        });

        if let Some(task_type) = task_type
            && let Some(registration) = task_registration(task_type)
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
