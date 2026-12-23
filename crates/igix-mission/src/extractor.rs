//! Recorded-call schemas, lossless raw tasks and typed mission extraction.

use igix_qvm::{RecordedCall, Value};

use crate::{
    builder::Builder,
    environment::{
        FlatSky, FlatSkyLayer, HeightMapTask, TerrainDiscardTask, TerrainLightMapTask,
        TextureModifier,
    },
    error::{MissionError, MissionErrorKind},
    lighting::{
        DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
        LightmapInfoRecord, MipMapControlRecord,
    },
    lod::{LodSettingsRecord, ModelLodSettingsRecord},
    placements::{Building, Door, EditRigidObj, HumanPlayerSpawn},
    schema::TaskDeclaration,
    static_objects::{
        ExplodeObjectRecord, FenceRecord, SecurityCameraRecord, SplineObjRecord,
        SplineObjWaypointRecord, StaticModelRecord, SwitchRecord, TerminalRecord, WireRecord,
    },
    terrain::TerrainTables,
    value::{value_int, value_string},
};

/// Confirmed mission-manifest fields with pending fields kept raw and unused.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionManifest {
    /// Mission table id from DefineMission argument zero.
    pub mission_id: i32,

    /// Localization key for the mission name.
    pub name_key: String,

    /// Localization key for the mission description.
    pub description_key: String,

    /// Next mission id from DefineMission argument four; `-1` for the undefined sentinel.
    pub next_mission_id: i32,

    /// Confirmed level resource path from argument five.
    pub level_resource_path: String,

    /// Confirmed common resource path from argument six.
    pub common_resource_path: String,

    /// Mission picture resource name from argument ten.
    pub picture_resource: String,

    /// Pending raw argument three, unused for path resolution.
    pub pending_field_empty_string: Value,

    /// Pending raw argument seven, unused for path resolution or discovery.
    pub pending_field_duplicate_level_path: Value,

    /// Pending raw argument eight, unused for path resolution or discovery.
    pub pending_field_location_directory: Value,

    /// Pending raw argument nine, unused for path resolution or discovery.
    pub pending_field_level_directory: Value,
}

/// Lossless raw `Task_New` call record retained for every task instance.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTask {
    /// Logical script path containing the call.
    pub script: String,

    /// Code-relative PC of the CALL instruction.
    pub pc: usize,

    /// Raw first integer task id argument.
    pub task_id: i32,

    /// Raw task type name argument.
    pub type_name: String,

    /// Raw task script name argument.
    pub script_name: String,

    /// Complete original callback argument list; trailing arguments stay raw.
    pub arguments: Vec<Value>,
}

/// Lossless declaration and task script output without a mission manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptTaskCatalog {
    /// Parsed `Task_DeclareParameters` records in callback order.
    pub declarations: Vec<TaskDeclaration>,

    /// Every `Task_New` record in callback order.
    pub raw_tasks: Vec<RawTask>,
}

/// Extracted mission manifest, raw tasks, placements and sky records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionWorldData {
    /// Confirmed manifest metadata and pending raw fields.
    pub manifest: MissionManifest,

    /// All parsed Task_DeclareParameters metadata in recording order.
    pub declarations: Vec<TaskDeclaration>,

    /// Every Task_New record losslessly in recording order.
    pub raw_tasks: Vec<RawTask>,

    /// Typed static building placements.
    pub buildings: Vec<Building>,

    /// Typed static rigid-prop placements.
    pub rigid_objects: Vec<EditRigidObj>,

    /// Typed door placements and motion fields.
    pub doors: Vec<Door>,

    /// Typed HumanPlayer spawn records.
    pub human_players: Vec<HumanPlayerSpawn>,

    /// Terrain tile-map and material tables from terrain callbacks.
    pub terrain: TerrainTables,

    /// Typed FlatSky definitions.
    pub flat_skies: Vec<FlatSky>,
}

/// Extracted mission sky layers, terrain modifiers, heights and lighting records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionEnvironmentData {
    /// Typed FlatSkyLayer definitions.
    pub flat_sky_layers: Vec<FlatSkyLayer>,

    /// Typed TextureModifier tasks.
    pub texture_modifiers: Vec<TextureModifier>,

    /// Typed HeightMap tasks.
    pub height_maps: Vec<HeightMapTask>,

    /// Typed DiscardTerrain tasks.
    pub terrain_discards: Vec<TerrainDiscardTask>,

    /// Typed TerrainLightMap tasks.
    pub terrain_light_maps: Vec<TerrainLightMapTask>,

    /// Typed GlobalLight tasks.
    pub global_lights: Vec<GlobalLightRecord>,

    /// Typed Dirlight tasks.
    pub dir_lights: Vec<DirlightRecord>,

    /// Selected MipMapControl task, when authored.
    pub mipmap_control: Option<MipMapControlRecord>,
}

/// Extracted mission lighting keyframes, lightmap info and static object records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionStaticData {
    /// Typed GlobalLightKeyframe tasks.
    pub global_light_keyframes: Vec<GlobalLightKeyframeRecord>,

    /// Typed DirlightKeyframe tasks.
    pub dir_light_keyframes: Vec<DirlightKeyframeRecord>,

    /// Typed LightmapInfo tasks.
    pub lightmap_infos: Vec<LightmapInfoRecord>,

    /// Typed Fence tasks.
    pub fences: Vec<FenceRecord>,

    /// Typed Wire tasks.
    pub wires: Vec<WireRecord>,

    /// Typed Switch tasks.
    pub switches: Vec<SwitchRecord>,

    /// Typed Terminal tasks.
    pub terminals: Vec<TerminalRecord>,
}

/// Extracted mission LOD scale and per-model explicit distance records.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MissionLodData {
    /// Last authored `LODSettings` task in the mission objects script.
    pub lod_settings: Option<LodSettingsRecord>,

    /// Explicit per-model LOD distance settings in script order.
    pub model_lod_settings: Vec<ModelLodSettingsRecord>,
}

/// Extracted mission explodables, effects, cameras and spline records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionEffectData {
    /// Typed ExplodeObject tasks.
    pub explode_objects: Vec<ExplodeObjectRecord>,

    /// Typed Smoke particle-emitter tasks.
    pub smoke_effects: Vec<crate::SmokeRecord>,

    /// Typed RainEffect weather tasks.
    pub rain_effects: Vec<crate::RainEffectRecord>,

    /// Typed MineField tasks.
    pub mine_fields: Vec<crate::MineFieldRecord>,

    /// Typed SCamera tasks.
    pub security_cameras: Vec<SecurityCameraRecord>,

    /// Typed SplineObj tasks.
    pub spline_objects: Vec<SplineObjRecord>,

    /// Typed SplineObjWaypoint tasks.
    pub spline_waypoints: Vec<SplineObjWaypointRecord>,
}

/// Extracted mission static models, trains, patrol and weapon records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionModelData {
    /// Typed additional static model-family placements in task order.
    pub static_models: Vec<StaticModelRecord>,

    /// Typed `Train` placements in task order.
    pub trains: Vec<crate::TrainRecord>,

    /// Typed `PatrolPath` containers in task order.
    pub patrol_paths: Vec<crate::PatrolPathRecord>,

    /// Typed `PatrolPathCommand` steps in task order.
    pub patrol_commands: Vec<crate::PatrolPathCommandRecord>,

    /// Typed `HumanAI` records in task order.
    pub human_ai: Vec<crate::HumanAiRecord>,

    /// Typed `Gun` child task records in task order.
    pub guns: Vec<crate::GunRecord>,

    /// Typed `AddAmmo` child task records in task order.
    pub add_ammo: Vec<crate::AddAmmoRecord>,
}

/// Extracted mission pickups, AI graphs and unknown declaration records.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionSummaryData {
    /// Typed `GunPickup` task records in task order.
    pub gun_pickups: Vec<crate::GunPickupRecord>,

    /// Typed `AmmoPickup` task records in task order.
    pub ammo_pickups: Vec<crate::AmmoPickupRecord>,

    /// Typed `AIGraph` task metadata in task order.
    pub ai_graph_tasks: Vec<crate::AiGraphTaskRecord>,

    /// Loaded AI navigation graphs paired with their task metadata.
    pub ai_graphs: Vec<crate::AiGraphRecord>,

    /// Distinct observed Task_New type names outside the canonical taxonomy.
    pub unknown_task_types: Vec<String>,

    /// Distinct declared task type names outside the canonical taxonomy.
    pub unknown_declaration_types: Vec<String>,
}

/// Fully extracted mission bootstrap data with typed projections and raw tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionData {
    /// Extracted mission manifest, raw tasks, placements and sky records.
    pub world_state: MissionWorldData,

    /// Extracted mission sky layers, terrain modifiers, heights and lighting records.
    pub environment_state: MissionEnvironmentData,

    /// Extracted mission lighting keyframes, lightmap info and static object records.
    pub static_state: MissionStaticData,

    /// Extracted mission LOD settings and per-model distance records.
    pub lod_state: MissionLodData,

    /// Extracted mission explodables, effects, cameras and spline records.
    pub effect_state: MissionEffectData,

    /// Extracted mission static models, trains, patrol and weapon records.
    pub model_state: MissionModelData,

    /// Extracted mission pickups, AI graphs and unknown declaration records.
    pub summary_state: MissionSummaryData,
}

impl MissionData {
    /// Extracts typed and raw mission records from recorded bootstrap calls.
    pub fn extract(calls: &[RecordedCall]) -> Result<Self, MissionError> {
        let mut builder = Builder::new();

        for call in calls {
            builder.add_call(call)?;
        }

        builder.finish()
    }

    /// Returns one raw task by its stable index.
    #[must_use]
    pub fn raw_task(&self, index: usize) -> Option<&RawTask> {
        self.world_state.raw_tasks.get(index)
    }
}

impl MissionManifest {
    /// Extracts the unique `DefineMission` manifest from recorded calls.
    pub fn extract(calls: &[RecordedCall]) -> Result<Self, MissionError> {
        let mut manifest = None;

        for call in calls {
            if call.name != "DefineMission" {
                continue;
            }

            let parsed = Self::parse_define(call)?;

            if manifest.is_some() {
                return Err(MissionError::at(
                    MissionErrorKind::DuplicateMissionDefinition,
                    &call.script,
                    call.pc,
                    "second DefineMission callback recorded",
                ));
            }

            manifest = Some(parsed);
        }

        manifest.ok_or_else(|| {
            MissionError::without_offset(
                MissionErrorKind::MissingMissionDefinition,
                "bootstrap",
                "no DefineMission callback recorded",
            )
        })
    }

    /// Parses one `DefineMission` callback with its confirmed and pending fields.
    pub(crate) fn parse_define(call: &RecordedCall) -> Result<Self, MissionError> {
        if call.arguments.len() != 11 {
            return Err(MissionError::at(
                MissionErrorKind::MalformedCallback,
                &call.script,
                call.pc,
                format!(
                    "DefineMission expects 11 arguments, found {}",
                    call.arguments.len()
                ),
            ));
        }

        let arguments = &call.arguments;
        let mission_id = value_int(&arguments[0], &call.script, call.pc, "DefineMission.id")?;
        let name_key = value_string(&arguments[1], &call.script, call.pc, "DefineMission.name")?;
        let description_key = value_string(
            &arguments[2],
            &call.script,
            call.pc,
            "DefineMission.description",
        )?;
        let next_mission_id = match &arguments[4] {
            Value::Identifier { name }
                if name.eq_ignore_ascii_case("MISSION_NEXT_MISSION_UNDEFINED") =>
            {
                -1
            }
            value => value_int(value, &call.script, call.pc, "DefineMission.nextId")?,
        };
        let paths = parse_manifest_paths(call, arguments)?;
        let picture_resource = value_string(
            &arguments[10],
            &call.script,
            call.pc,
            "DefineMission.picture",
        )?;

        Ok(Self {
            mission_id,
            name_key,
            description_key,
            next_mission_id,
            level_resource_path: paths.level_resource_path,
            common_resource_path: paths.common_resource_path,
            picture_resource,
            pending_field_empty_string: arguments[3].clone(),
            pending_field_duplicate_level_path: arguments[7].clone(),
            pending_field_location_directory: arguments[8].clone(),
            pending_field_level_directory: arguments[9].clone(),
        })
    }
}

/// Validated level and common resource paths from DefineMission.
struct ManifestPaths {
    /// Confirmed level resource archive path.
    level_resource_path: String,

    /// Confirmed common resource archive path.
    common_resource_path: String,
}

/// Parses and validates the confirmed level and common resource paths.
fn parse_manifest_paths(
    call: &RecordedCall,
    arguments: &[Value],
) -> Result<ManifestPaths, MissionError> {
    let level_resource_path = value_string(
        &arguments[5],
        &call.script,
        call.pc,
        "DefineMission.levelPath",
    )?;
    let common_resource_path = value_string(
        &arguments[6],
        &call.script,
        call.pc,
        "DefineMission.commonPath",
    )?;

    if level_resource_path.is_empty() || common_resource_path.is_empty() {
        return Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            "DefineMission resource paths must be nonempty",
        ));
    }

    Ok(ManifestPaths {
        level_resource_path,
        common_resource_path,
    })
}
