//! End-to-end bootstrap script loading from a retail data root.

use igix_assets::DataRoot;
use igix_core::MissionPath;

use crate::error::{MissionError, MissionErrorKind};
use crate::extractor::{MissionData, MissionManifest, ScriptTaskCatalog};
use crate::script::MissionRuntime;

#[bon::bon]
impl MissionData {
    /// Loads the mission bootstrap scripts and builds typed mission data.
    ///
    /// Runs `mission.qvm`, resolves the confirmed level path, then runs
    /// `objects.qvm` and `terrain/terrain.qvm` through native bootstrap bindings
    /// that update typed mission data directly.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn load(root: &DataRoot, mission: &MissionPath) -> Result<Self, MissionError> {
        let mission_script = format!("missions/{mission}/mission.qvm");
        let mut runtime =
            MissionRuntime::new().map_err(|error| MissionError::from_bootstrap(&error))?;

        runtime.run_script_file(root, &mission_script)?;

        let level_path = runtime
            .state()
            .manifest()
            .ok_or_else(|| {
                MissionError::without_offset(
                    MissionErrorKind::MissingMissionDefinition,
                    "bootstrap",
                    "no DefineMission callback recorded",
                )
            })?
            .level_resource_path
            .clone();
        let objects_script = format!("{level_path}/objects.qvm");
        let terrain_script = format!("{level_path}/terrain/terrain.qvm");

        runtime.run_script_file(root, &objects_script)?;
        runtime.run_script_file(root, &terrain_script)?;

        let mut mission = runtime.into_state().finish()?;

        mission.lod_state.model_lod_settings = load_global_model_lod_settings(root)?;
        crate::ai_graph::load_ai_graphs(root, &mut mission)?;

        Ok(mission)
    }
}

/// Loads the optional global `lod.qvm` explicit model distance settings.
fn load_global_model_lod_settings(
    root: &DataRoot,
) -> Result<Vec<crate::ModelLodSettingsRecord>, MissionError> {
    let bytes = match root.read_relative("lod.qvm") {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == igix_assets::AssetErrorKind::MissingFile => {
            return Ok(Vec::new());
        }
        Err(error) => return Err(MissionError::from_asset(&error)),
    };
    let mut runtime =
        MissionRuntime::new().map_err(|error| MissionError::from_bootstrap(&error))?;

    runtime.run_script_bytes("lod.qvm", &bytes)?;

    runtime.into_state().finish_model_lod_settings()
}

#[bon::bon]
impl MissionManifest {
    /// Parses only the `DefineMission` manifest from in-memory mission script bytes.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn parse_script(logical_path: &str, bytes: &[u8]) -> Result<Self, MissionError> {
        let mut runtime =
            MissionRuntime::new().map_err(|error| MissionError::from_bootstrap(&error))?;

        runtime.run_script_bytes(logical_path, bytes)?;

        runtime.state().manifest().cloned().ok_or_else(|| {
            MissionError::without_offset(
                MissionErrorKind::MissingMissionDefinition,
                "bootstrap",
                "no DefineMission callback recorded",
            )
        })
    }
}

#[bon::bon]
impl ScriptTaskCatalog {
    /// Loads declaration/task metadata from one generic task QVM script.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn load(root: &DataRoot, logical_path: &str) -> Result<Self, MissionError> {
        let mut runtime =
            MissionRuntime::new().map_err(|error| MissionError::from_bootstrap(&error))?;

        runtime.run_script_file(root, logical_path)?;

        runtime.into_state().finish_task_catalog()
    }
}
