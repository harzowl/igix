//! Mission setup, spawn derivation and manifest next-mission lookup.

use igix_assets::DataRoot;
use igix_core::HUMAN_BODY_ORIGIN_HEIGHT;
use igix_mission::MissionData;

use crate::coords::{MissionOriginExt, ObjectPositionExt};
use crate::definitions::GameplayDefinitions;
use crate::error::GameplayError;
use crate::flow::MissionFlowRuntime;
use crate::player::{CameraPose, CollisionWorld, PlayerController, WorldVector};
use crate::systems::{AiAgent, AiScriptRuntime, NavigationGraph};

use super::ai::seed_ai_scripts;
use super::ai_agents::mission_ai_agents;
use super::ai_tasks::AiTaskTargets;
use super::input_recording::InputJournal;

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

    /// Active authored input recording or playback journal.
    pub(super) input_journal: Option<InputJournal>,
}

impl MissionSetup {
    /// Initializes flow, player, AI agents and scripts for one mission.
    pub(super) fn initialize(
        root: &DataRoot,
        mission_rel: &str,
        mission: &MissionData,
        spawn_position: WorldVector,
        spawn_yaw: f64,
        definitions: &GameplayDefinitions,
        difficulty: &str,
    ) -> Result<Self, GameplayError> {
        let flow = MissionFlowRuntime::load(mission)?;
        let input_journal = InputJournal::from_flow(root, &flow)?;
        let mut player = PlayerController::new(spawn_position)
            .motion_state(
                crate::player::controller::PlayerControllerMotionState::new(spawn_yaw).build(),
            )
            .build();

        player.set_max_health(definitions.player.general.max_health());
        player.start_airborne();

        let last_camera = player.camera_pose(&CollisionWorld::default());
        let navigation = NavigationGraph::from_mission(mission);
        let mut ai =
            mission_ai_agents(mission, spawn_position, spawn_yaw, definitions, difficulty)?;
        let mut ai_scripts = AiScriptRuntime::builder()
            .root(root)
            .mission_rel(mission_rel)
            .mission(mission)
            .globals(flow.globals_handle())
            .build()?;

        let ai_task_targets = AiTaskTargets::from_mission(mission);

        seed_ai_scripts(&mut ai, &mut ai_scripts, &navigation, &ai_task_targets)?;

        Ok(Self {
            flow,
            player,
            last_camera,
            ai,
            ai_scripts,
            navigation,
            ai_task_targets,
            input_journal,
        })
    }
}

/// Render-local mission spawn position and facing yaw for a new player controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MissionSpawn {
    /// Render-local starting player position in metres.
    pub(crate) position: WorldVector,

    /// Initial player yaw in degrees derived from the HumanPlayer gamma angle.
    pub(crate) yaw: f64,
}

impl MissionSpawn {
    /// Derives render-local spawn position and yaw from the mission HumanPlayer.
    pub(crate) fn from_mission(mission: &MissionData) -> Self {
        let Some(human) = mission.world_state.human_players.first() else {
            return Self {
                position: WorldVector::ZERO,
                yaw: 0.0,
            };
        };

        let yaw = f64::from(human.heading_model.gamma + std::f32::consts::PI).to_degrees();
        let origin = mission.mission_origin_engine();
        let position = human
            .position
            .object_to_local(origin)
            .offset_by(WorldVector::vertical(-HUMAN_BODY_ORIGIN_HEIGHT));

        Self { position, yaw }
    }
}
