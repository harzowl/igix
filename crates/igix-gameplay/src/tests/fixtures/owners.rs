//! Shared gameplay owner constructors for unit tests.

use igix_assets::DataRoot;
use igix_core::MissionPath;

use crate::GameplaySession;
use crate::player::{PlayerController, WorldVector};
use crate::systems::{AiAgent, AiPerception};

/// Creates a player controller at one spawn position and facing yaw.
pub(crate) fn player_at(position: WorldVector, yaw_degrees: f64) -> PlayerController {
    PlayerController::new(position)
        .motion_state(
            crate::player::controller::PlayerControllerMotionState::new(yaw_degrees).build(),
        )
        .build()
}

/// Creates an idle AI agent with the supplied perception limits.
pub(crate) fn agent_at(
    id: i32,
    team: i32,
    position: WorldVector,
    yaw_degrees: f64,
    perception: AiPerception,
) -> AiAgent {
    let core = crate::systems::ai::AiAgentCore::new(id, team, yaw_degrees).build();

    AiAgent::new(core, position, perception).build()
}

/// Loads one corpus gameplay session at the mission spawn point.
pub(crate) fn corpus_session(level: &str) -> GameplaySession {
    let data_root = DataRoot::open(igix_test_support::corpus_root()).expect("open corpus root");
    let mission_file = MissionPath::parse(level).expect("mission path");

    let mut session = GameplaySession::builder()
        .root(&data_root)
        .mission_path(&mission_file)
        .spawn_position(WorldVector::ZERO)
        .spawn_yaw(0.0)
        .build()
        .expect("level session");
    crate::tests::loader::install_test_weapon_model_points(&mut session);
    crate::tests::loader::install_test_actor_collision_bounds(&mut session);

    session
}
