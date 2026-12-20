//! End-to-end bootstrap script loading from a retail data root.

use igix_assets::DataRoot;
use igix_core::MissionPath;

use crate::error::{MissionError, MissionErrorKind};
use crate::extractor::{MissionData, ScriptTaskCatalog};
use crate::script::{mission_runtime, run_script_bytes, run_script_file};

/// Loads the mission bootstrap scripts and builds typed mission data.
///
/// Runs `mission.qvm`, resolves the confirmed level path, then runs
/// `objects.qvm` and `terrain/terrain.qvm` through native bootstrap bindings
/// that update typed mission data directly.
pub fn load_mission(root: &DataRoot, mission: &MissionPath) -> Result<MissionData, MissionError> {
    let mission_script = format!("missions/{mission}/mission.qvm");
    let mut runtime = mission_runtime().map_err(|error| MissionError::from_bootstrap(&error))?;

    run_script_file(&mut runtime, root, &mission_script)?;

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

    run_script_file(&mut runtime, root, &objects_script)?;
    run_script_file(&mut runtime, root, &terrain_script)?;

    let mut mission = runtime.into_state().finish()?;

    crate::ai_graph::load_ai_graphs(root, &mut mission)?;

    Ok(mission)
}

/// Parses only the `DefineMission` manifest from in-memory mission script bytes.
pub fn parse_mission_manifest(
    logical_path: &str,
    bytes: &[u8],
) -> Result<crate::MissionManifest, MissionError> {
    let mut runtime = mission_runtime().map_err(|error| MissionError::from_bootstrap(&error))?;

    run_script_bytes(&mut runtime, logical_path, bytes)?;

    runtime.state().manifest().cloned().ok_or_else(|| {
        MissionError::without_offset(
            MissionErrorKind::MissingMissionDefinition,
            "bootstrap",
            "no DefineMission callback recorded",
        )
    })
}

/// Loads declaration/task metadata from one generic task QVM script.
pub fn load_task_script(
    root: &DataRoot,
    logical_path: &str,
) -> Result<ScriptTaskCatalog, MissionError> {
    let mut runtime = mission_runtime().map_err(|error| MissionError::from_bootstrap(&error))?;

    run_script_file(&mut runtime, root, logical_path)?;

    runtime.into_state().finish_task_catalog()
}
