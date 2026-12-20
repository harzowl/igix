//! Incremental mission extraction state and typed task dispatch.

mod static_tasks;

use std::collections::HashSet;

use igix_qvm::RecordedCall;

use crate::environment::{
    FlatSky, FlatSkyLayer, HeightMapTask, TerrainDiscardTask, TerrainLightMapTask, TextureModifier,
    extract_discard_terrain, extract_flat_sky, extract_flat_sky_layer, extract_height_map,
    extract_terrain_lightmap, extract_texture_modifier,
};
use crate::error::{MissionError, MissionErrorKind};
use crate::extractor::{
    MissionData, MissionManifest, RawTask, ScriptTaskCatalog, parse_define_mission,
};
use crate::lighting::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightmapInfoRecord, extract_dirlight, extract_dirlight_keyframe, extract_global_light,
    extract_global_light_keyframe, extract_lightmap_info,
};
use crate::patrol::{HumanAiRecord, PatrolPathCommandRecord, PatrolPathRecord};
use crate::placements::{
    Building, Door, EditRigidObj, HumanPlayerSpawn, extract_building, extract_door,
    extract_edit_rigid, extract_human_player,
};
use crate::schema::{TaskDeclaration, TaskKind, schema_value_count, task_kind};
use crate::static_objects::{
    ExplodeObjectRecord, FenceRecord, SecurityCameraRecord, SplineObjRecord,
    SplineObjWaypointRecord, StaticModelRecord, SwitchRecord, TerminalRecord, TrainRecord,
    WireRecord,
};
use crate::terrain::{TerrainTables, extract_material, extract_tile_map};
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

    /// Non-negative task ids already registered for duplicate checks.
    task_ids: HashSet<i32>,

    /// Tile-set indices already registered for duplicate checks.
    tile_map_ids: HashSet<i32>,

    /// Material indices already registered for duplicate checks.
    material_ids: HashSet<i32>,

    /// Typed Building projections in task order.
    buildings: Vec<Building>,

    /// Typed EditRigidObj projections in task order.
    rigid_objects: Vec<EditRigidObj>,

    /// Typed Door projections in task order.
    doors: Vec<Door>,

    /// Typed HumanPlayer projections in task order.
    human_players: Vec<HumanPlayerSpawn>,

    /// Terrain tile-map and material tables.
    terrain: TerrainTables,

    /// Typed FlatSky projections in task order.
    flat_skies: Vec<FlatSky>,

    /// Typed FlatSkyLayer projections in task order.
    flat_sky_layers: Vec<FlatSkyLayer>,

    /// Typed TextureModifier projections in task order.
    texture_modifiers: Vec<TextureModifier>,

    /// Typed HeightMap projections in task order.
    height_maps: Vec<HeightMapTask>,

    /// Typed DiscardTerrain projections in task order.
    terrain_discards: Vec<TerrainDiscardTask>,

    /// Typed TerrainLightMap projections in task order.
    terrain_light_maps: Vec<TerrainLightMapTask>,

    /// Typed GlobalLight projections in task order.
    global_lights: Vec<GlobalLightRecord>,

    /// Typed Dirlight projections in task order.
    dir_lights: Vec<DirlightRecord>,

    /// Typed GlobalLightKeyframe projections in task order.
    global_light_keyframes: Vec<GlobalLightKeyframeRecord>,

    /// Typed DirlightKeyframe projections in task order.
    dir_light_keyframes: Vec<DirlightKeyframeRecord>,

    /// Typed LightmapInfo projections in task order.
    lightmap_infos: Vec<LightmapInfoRecord>,

    /// Typed Fence projections in task order.
    fences: Vec<FenceRecord>,

    /// Typed Wire projections in task order.
    wires: Vec<WireRecord>,

    /// Typed Switch projections in task order.
    switches: Vec<SwitchRecord>,

    /// Typed Terminal projections in task order.
    terminals: Vec<TerminalRecord>,

    /// Typed ExplodeObject projections in task order.
    explode_objects: Vec<ExplodeObjectRecord>,

    /// Typed SCamera projections in task order.
    security_cameras: Vec<SecurityCameraRecord>,

    /// Typed SplineObj projections in task order.
    spline_objects: Vec<SplineObjRecord>,

    /// Typed SplineObjWaypoint projections in task order.
    spline_waypoints: Vec<SplineObjWaypointRecord>,

    /// Typed additional static model-family placements in task order.
    static_models: Vec<StaticModelRecord>,

    /// Typed `Train` placements in task order.
    trains: Vec<TrainRecord>,

    /// Typed patrol path containers in task order.
    patrol_paths: Vec<PatrolPathRecord>,

    /// Typed patrol path commands in task order.
    patrol_commands: Vec<PatrolPathCommandRecord>,

    /// Typed human AI records in task order.
    human_ai: Vec<HumanAiRecord>,
}

impl Builder {
    /// Creates empty extraction state ready for native callback updates.
    pub(crate) fn new() -> Self {
        Self {
            manifest: None,
            declarations: Vec::new(),
            failure: None,
            raw_tasks: Vec::new(),
            task_ids: HashSet::new(),
            tile_map_ids: HashSet::new(),
            material_ids: HashSet::new(),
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
            security_cameras: Vec::new(),
            spline_objects: Vec::new(),
            spline_waypoints: Vec::new(),
            static_models: Vec::new(),
            trains: Vec::new(),
            patrol_paths: Vec::new(),
            patrol_commands: Vec::new(),
            human_ai: Vec::new(),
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
        let declaration = crate::schema::parse_declaration(call)?;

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
            security_cameras: self.security_cameras,
            spline_objects: self.spline_objects,
            spline_waypoints: self.spline_waypoints,
            static_models: self.static_models,
            trains: self.trains,
            patrol_paths: self.patrol_paths,
            patrol_commands: self.patrol_commands,
            human_ai: self.human_ai,
        })
    }

    /// Finalizes a generic task script catalog that requires no manifest.
    pub(crate) fn finish_task_catalog(mut self) -> Result<ScriptTaskCatalog, MissionError> {
        if let Some(error) = self.take_pending_failure() {
            return Err(error);
        }

        Ok(ScriptTaskCatalog {
            declarations: self.declarations,
            raw_tasks: self.raw_tasks,
        })
    }

    /// Parses one Task_New, retains its raw record and builds any typed projection.
    pub(crate) fn add_task(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let (task_id, type_name, script_name) = task_header(call)?;

        if task_id >= 0 && !self.task_ids.insert(task_id) {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateTaskId,
                &call.script,
                call.pc,
                format!("task id {task_id} was already registered"),
            ));
        }

        let kind = task_kind(&type_name);

        if let Some(kind) = kind {
            let required_values = schema_value_count(kind);

            if call.arguments.len() < 3 + required_values {
                return Err(MissionError::at(
                    MissionErrorKind::MalformedCallback,
                    &call.script,
                    call.pc,
                    format!(
                        "{type_name} needs {required_values} field values, found {}",
                        call.arguments.len().saturating_sub(3)
                    ),
                ));
            }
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
            type_name: type_name.clone(),
            script_name,
            arguments: call.arguments.clone(),
        });

        if let Some(kind) = kind {
            self.add_typed(call, kind, header)?;
        } else {
            self.add_static_object(call, &type_name, header)?;
        }

        Ok(())
    }

    /// Dispatches a supported category to its typed schema projection.
    fn add_typed(
        &mut self,
        call: &RecordedCall,
        kind: TaskKind,
        header: TaskHeader,
    ) -> Result<(), MissionError> {
        match kind {
            TaskKind::Building => self.buildings.push(extract_building(call, header)?),
            TaskKind::EditRigidObj => {
                self.rigid_objects.push(extract_edit_rigid(call, header)?);
            }
            TaskKind::Door => self.doors.push(extract_door(call, header)?),
            TaskKind::HumanPlayer => {
                self.human_players.push(extract_human_player(call, header)?);
            }
            TaskKind::FlatSky => self.flat_skies.push(extract_flat_sky(call, header)?),
            TaskKind::FlatSkyLayer => {
                self.flat_sky_layers
                    .push(extract_flat_sky_layer(call, header)?);
            }
            TaskKind::TextureModifier => {
                self.texture_modifiers
                    .push(extract_texture_modifier(call, header)?);
            }
            TaskKind::HeightMap => {
                self.height_maps.push(extract_height_map(call, header)?);
            }
            TaskKind::DiscardTerrain => {
                self.terrain_discards
                    .push(extract_discard_terrain(call, header)?);
            }
            TaskKind::TerrainLightMap => {
                self.terrain_light_maps
                    .push(extract_terrain_lightmap(call, header)?);
            }
            TaskKind::GlobalLight => {
                self.global_lights.push(extract_global_light(call, header)?);
            }
            TaskKind::Dirlight => self.dir_lights.push(extract_dirlight(call, header)?),
            TaskKind::GlobalLightKeyframe => {
                self.global_light_keyframes
                    .push(extract_global_light_keyframe(call, header)?);
            }
            TaskKind::DirlightKeyframe => {
                self.dir_light_keyframes
                    .push(extract_dirlight_keyframe(call, header)?);
            }
            TaskKind::LightmapInfo => {
                self.lightmap_infos
                    .push(extract_lightmap_info(call, header)?);
            }
        }

        Ok(())
    }

    /// Adds one terrain tile map while rejecting duplicate table indices.
    pub(crate) fn add_tile_map(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let tile_map = extract_tile_map(call)?;

        if !self.tile_map_ids.insert(tile_map.tile_set_index) {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateTableIndex,
                &call.script,
                call.pc,
                format!("duplicate tile-set index {}", tile_map.tile_set_index),
            ));
        }

        self.terrain.tile_maps.push(tile_map);

        Ok(())
    }

    /// Adds one terrain material while rejecting duplicate table indices.
    pub(crate) fn add_material(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let material = extract_material(call)?;

        if !self.material_ids.insert(material.material_index) {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateTableIndex,
                &call.script,
                call.pc,
                format!("duplicate material index {}", material.material_index),
            ));
        }

        self.terrain.materials.push(material);

        Ok(())
    }
}

/// Validates and returns Task_New header arguments: id, type name, script name.
fn task_header(call: &RecordedCall) -> Result<(i32, String, String), MissionError> {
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

    Ok((task_id, type_name, script_name))
}
