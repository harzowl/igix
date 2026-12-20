//! Mission setup, spawn derivation and manifest next-mission lookup.

use std::fs;

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_mission::{MissionData, extract_manifest};
use igix_qvm::{Interpreter, RecordingHost};

use crate::definitions::{HumanPlayerGeneral, PlayerLocomotion};
use crate::error::GameplayError;
use crate::flow::MissionFlowRuntime;
use crate::player::{CameraPose, CollisionWorld, PlayerController, PlayerInput, WorldVector};
use crate::systems::{AiAgent, AiScriptRuntime};

use super::ai::{mission_ai_agents, seed_ai_scripts};

/// Prepared runtime state shared by initial mission load and chain advance.
pub(super) struct MissionSetup {
    /// Loaded mission flow runtime.
    pub(super) flow: MissionFlowRuntime,

    /// Initialized player controller.
    pub(super) player: PlayerController,

    /// Initial resolved camera pose from the first player tick.
    pub(super) last_camera: CameraPose,

    /// Spawned AI agents with initial actions applied.
    pub(super) ai: Vec<AiAgent>,

    /// Seeded mission AI script runtime.
    pub(super) ai_scripts: AiScriptRuntime,
}

/// Initializes flow, player, AI agents and scripts for one mission.
pub(super) fn initialize_mission(
    root: &DataRoot,
    mission_rel: &str,
    mission: &MissionData,
    general: &HumanPlayerGeneral,
    locomotion: &PlayerLocomotion,
    spawn_position: WorldVector,
    spawn_yaw: f64,
) -> Result<MissionSetup, GameplayError> {
    let flow = MissionFlowRuntime::load(mission)?;
    let player = PlayerController::new(spawn_position, spawn_yaw);
    let last_camera = PlayerController::new(spawn_position, spawn_yaw)
        .step(
            &PlayerInput::default(),
            general,
            locomotion,
            &[],
            &CollisionWorld::default(),
        )
        .camera;
    let mut ai = mission_ai_agents(mission, spawn_position, spawn_yaw);
    let mut ai_scripts = AiScriptRuntime::load(root, mission_rel, mission)?;

    seed_ai_scripts(&mut ai, &mut ai_scripts)?;

    Ok(MissionSetup {
        flow,
        player,
        last_camera,
        ai,
        ai_scripts,
    })
}

/// Finds the mission directory whose `mission.qvm` declares one mission id.
pub(super) fn find_mission_path(
    root: &DataRoot,
    target_id: i32,
) -> Result<Option<String>, GameplayError> {
    let missions = root.path().join("missions");

    for location in sorted_dirs(&missions) {
        let location_path = missions.join(&location);

        for level in sorted_dirs(&location_path) {
            let script_path = location_path.join(&level).join("mission.qvm");
            let Ok(bytes) = fs::read(&script_path) else {
                continue;
            };
            let Ok(file) = QvmFile::parse(&bytes) else {
                continue;
            };
            let mut host = RecordingHost::new();

            if Interpreter::new()
                .run("mission.qvm", &file, &mut host)
                .is_err()
            {
                continue;
            }

            if let Ok(manifest) = extract_manifest(host.calls())
                && manifest.mission_id == target_id
            {
                return Ok(Some(format!("{location}/{level}")));
            }
        }
    }

    Ok(None)
}

/// Derives render-local spawn position and yaw from the mission HumanPlayer.
pub(super) fn mission_spawn(mission: &MissionData) -> (WorldVector, f64) {
    let Some(human) = mission.human_players.first() else {
        return (WorldVector::new(0.0, 0.0, 0.0), 0.0);
    };

    let _ = igix_core::RawPosition {
        x: f64::from(human.position.x),
        y: f64::from(human.position.y),
        z: f64::from(human.position.z),
    };
    let yaw = f64::from(human.gamma + std::f32::consts::PI).to_degrees();

    (WorldVector::new(0.0, 0.0, 0.0), yaw)
}

/// Lists directory names beneath one path in deterministic sorted order.
fn sorted_dirs(path: &std::path::Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .collect();

    names.sort();

    names
}
