//! Mission setup, spawn derivation and manifest next-mission lookup.

use std::fs;

use igix_assets::{AssetErrorKind, DataRoot};
use igix_mission::{MissionData, parse_mission_manifest};

use crate::definitions::{GameplayDefinitions, PlayerProfile, load_player_profiles};
use crate::error::GameplayError;
use crate::flow::MissionFlowRuntime;
use crate::player::{CameraPose, CollisionWorld, PlayerController, WorldVector};
use crate::systems::{AiAgent, AiScriptRuntime, NavigationGraph};

use super::ai::seed_ai_scripts;
use super::ai_agents::mission_ai_agents;
use super::ai_tasks::{AiTaskTargets, mission_ai_task_targets};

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

    /// Loaded navigation graphs with local coordinate conversion.
    pub(super) navigation: NavigationGraph,

    /// Loaded switch and stationary-gun task activation targets.
    pub(super) ai_task_targets: AiTaskTargets,
}

/// Initializes flow, player, AI agents and scripts for one mission.
pub(super) fn initialize_mission(
    root: &DataRoot,
    mission_rel: &str,
    mission: &MissionData,
    spawn_position: WorldVector,
    spawn_yaw: f64,
    definitions: &GameplayDefinitions,
    difficulty: &str,
) -> Result<MissionSetup, GameplayError> {
    let flow = MissionFlowRuntime::load(mission)?;
    let player = PlayerController::new(spawn_position, spawn_yaw);
    let last_camera = player.camera_pose(&CollisionWorld::default());
    let navigation = NavigationGraph::from_mission(mission);
    let mut ai = mission_ai_agents(mission, spawn_position, spawn_yaw, definitions, difficulty);
    let mut ai_scripts =
        AiScriptRuntime::load_with_globals(root, mission_rel, mission, flow.globals_handle())?;

    let ai_task_targets = mission_ai_task_targets(mission);

    seed_ai_scripts(&mut ai, &mut ai_scripts, &navigation, &ai_task_targets)?;

    Ok(MissionSetup {
        flow,
        player,
        last_camera,
        ai,
        ai_scripts,
        navigation,
        ai_task_targets,
    })
}

/// Resolves the active player profile language, defaulting when config is absent.
pub(super) fn active_language(root: &DataRoot) -> Result<String, GameplayError> {
    Ok(active_profile(root)?.language)
}

/// Resolves the active player profile difficulty, defaulting when config is absent.
pub(super) fn active_difficulty(root: &DataRoot) -> Result<String, GameplayError> {
    Ok(active_profile(root)?.difficulty)
}

/// Reads the active config profile, or the default profile when config is absent.
fn active_profile(root: &DataRoot) -> Result<PlayerProfile, GameplayError> {
    let missing = root
        .read_relative("config.qvm")
        .err()
        .is_some_and(|error| error.kind() == AssetErrorKind::MissingFile);

    if missing {
        return Ok(PlayerProfile::default());
    }

    let catalog = load_player_profiles(root, "config.qvm")?;
    let index = usize::try_from(catalog.active_index).ok();

    Ok(index
        .and_then(|index| catalog.profiles.get(index).cloned())
        .or_else(|| catalog.profiles.first().cloned())
        .unwrap_or_default())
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

            if let Ok(manifest) = parse_mission_manifest("mission.qvm", &bytes)
                && manifest.mission_id == target_id
            {
                return Ok(Some(format!("{location}/{level}")));
            }
        }
    }

    Ok(None)
}

/// Render-local mission spawn position and facing yaw for a new player controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MissionSpawn {
    /// Render-local starting player position in metres.
    pub(super) position: WorldVector,

    /// Initial player yaw in degrees derived from the HumanPlayer gamma angle.
    pub(super) yaw: f64,
}

/// Derives render-local spawn position and yaw from the mission HumanPlayer.
pub(super) fn mission_spawn(mission: &MissionData) -> MissionSpawn {
    let Some(human) = mission.human_players.first() else {
        return MissionSpawn {
            position: WorldVector::ZERO,
            yaw: 0.0,
        };
    };

    let yaw = f64::from(human.gamma + std::f32::consts::PI).to_degrees();

    MissionSpawn {
        position: WorldVector::ZERO,
        yaw,
    }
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
