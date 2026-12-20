//! End-to-end bootstrap script loading from a retail data root.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_formats_qvm::QvmFile;
use igix_qvm::ScriptRuntime;

use crate::error::MissionError;
use crate::extractor::{MissionData, extract_manifest};

/// Loads the mission bootstrap scripts and extracts typed mission data.
///
/// Runs `mission.qvm`, resolves the confirmed level path, then runs
/// `objects.qvm` and `terrain/terrain.qvm` before extracting manifest, raw
/// tasks, typed placements, terrain tables, sky and lighting records.
pub fn load_mission(root: &DataRoot, mission: &MissionPath) -> Result<MissionData, MissionError> {
    let mission_script = format!("missions/{mission}/mission.qvm");
    let mut host = ScriptRuntime::with_recording_bindings(
        (),
        &[
            "DefineMission",
            "Task_DeclareParameters",
            "Task_New",
            "CreateTerrainTileMap",
            "CreateTerrainMaterial",
        ],
    )
    .map_err(|error| MissionError::from_bootstrap(&error))?;

    run_script(root, &mission_script, &mut host)?;

    let manifest = extract_manifest(host.recorded_calls())?;
    let objects_script = format!("{}/objects.qvm", manifest.level_resource_path);
    let terrain_script = format!("{}/terrain/terrain.qvm", manifest.level_resource_path);

    run_script(root, &objects_script, &mut host)?;
    run_script(root, &terrain_script, &mut host)?;

    MissionData::extract(host.recorded_calls())
}

/// Reads, parses and executes one QVM script into the recording runtime.
fn run_script(
    root: &DataRoot,
    logical_path: &str,
    host: &mut ScriptRuntime<()>,
) -> Result<(), MissionError> {
    let bytes = root
        .read_relative(logical_path)
        .map_err(|error| MissionError::from_asset(&error))?;
    let script =
        QvmFile::parse(&bytes).map_err(|error| MissionError::from_qvm(logical_path, &error))?;

    host.run(logical_path, &script)
        .map_err(|error| MissionError::from_bootstrap(&error))?;

    Ok(())
}
