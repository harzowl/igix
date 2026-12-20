//! Mission AI agent construction and script-action application.

use igix_mission::MissionData;

use crate::error::GameplayError;
use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiPerception, AiScriptEventType, AiScriptRuntime,
};

/// Builds AI agents from mission HumanAI placements and default perception.
pub(super) fn mission_ai_agents(
    mission: &MissionData,
    spawn: WorldVector,
    spawn_yaw: f64,
) -> Vec<AiAgent> {
    let perception = AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 50.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    };

    mission
        .human_ai
        .iter()
        .enumerate()
        .map(|(index, _record)| {
            let offset = index as f64 * 1.5;

            AiAgent::new(
                index as i32 + 1,
                2,
                WorldVector::new(spawn.x + offset, spawn.y, spawn.z + 4.0),
                spawn_yaw,
                perception,
            )
        })
        .collect()
}

/// Dispatches initial create and idle script events for every AI agent.
pub(super) fn seed_ai_scripts(
    agents: &mut [AiAgent],
    scripts: &mut AiScriptRuntime,
) -> Result<(), GameplayError> {
    for (index, agent) in agents.iter_mut().enumerate() {
        let position = agent.position;
        let yaw = agent.yaw_degrees;

        for event_type in [AiScriptEventType::Create, AiScriptEventType::Idle] {
            let actions = scripts.dispatch_event(index, event_type, position, position, yaw)?;

            apply_ai_actions(agent, &actions);
        }
    }

    Ok(())
}

/// Applies queued script actions to one deterministic AI agent.
pub(super) fn apply_ai_actions(agent: &mut AiAgent, actions: &[AiAction]) {
    for action in actions {
        apply_ai_action(agent, action);
    }
}

/// Applies one queued AI script action to agent state fields.
fn apply_ai_action(agent: &mut AiAgent, action: &AiAction) {
    match action {
        AiAction::Dead { .. } => {
            agent.state = AiAgentState::Dead;
            agent.ready_to_fire = false;
        }
        AiAction::Patrol { node_id, .. } => {
            if *node_id >= 0 && !agent.patrol_nodes.contains(node_id) {
                agent.patrol_nodes.push(*node_id);
            }

            if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
                agent.state = AiAgentState::Patrol;
            }
        }
        AiAction::Idle { .. } => {
            if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
                agent.state = AiAgentState::Idle;
            }
        }
        AiAction::Combat { .. } | AiAction::SetCombat { .. } | AiAction::FireAt { .. } => {
            if agent.state != AiAgentState::Dead {
                agent.state = AiAgentState::Engage;
            }
        }
        AiAction::PlayAnimation { clip_id, .. } => {
            agent.animation_clip_id = *clip_id;
        }
        AiAction::PlaySound { .. } => {}
        _ if agent.state != AiAgentState::Dead => {
            agent.state = AiAgentState::Alert;
        }
        _ => {}
    }
}
