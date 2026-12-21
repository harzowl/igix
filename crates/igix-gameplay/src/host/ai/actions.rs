//! Scripted prone and panic action application.

use crate::player::WorldVector;
use crate::systems::{AiAgent, AiAgentState, NavigationGraph, delay_ticks};

use super::install_node_route;

/// Applies `AIAction_FallFlat` using loaded graph criteria and profile distance.
pub(super) fn apply_fall_flat(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    duration_seconds: f32,
    event_position: WorldVector,
) {
    if agent.state == AiAgentState::Dead {
        return;
    }

    let Some(config) = agent.combat.weapon_state.config else {
        return;
    };
    let event_distance = event_position.minus(agent.position).length();
    let minimum = f64::from(
        config
            .ai_combat_combat
            .combat_lie_down_min_distance_metres
            .max(0.0),
    );

    if event_distance < minimum || navigation.position_is_stair(agent.core.graph_id, agent.position)
    {
        return;
    }

    let seconds = if duration_seconds.is_finite() {
        f64::from(duration_seconds.max(0.0))
    } else {
        0.0
    };

    agent.combat.weapon_state.prone_ticks_remaining = delay_ticks(seconds).max(1);
}

/// Applies `AIAction_RunPanicking` using script threshold and graph routes.
pub(super) fn apply_run_panicking(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    threshold: f32,
    event_position: WorldVector,
) {
    if agent.state == AiAgentState::Dead {
        return;
    }

    let limit = if threshold.is_finite() {
        f64::from(threshold.max(0.0))
    } else {
        0.0
    };
    let event_distance = event_position.minus(agent.position).length();

    if event_distance > limit {
        return;
    }

    let Some(node_id) =
        navigation.panic_node(agent.core.graph_id, agent.position, event_position, limit)
    else {
        return;
    };

    if install_node_route(agent, navigation, node_id, true) {
        agent.combat.weapon_state.panic_active = true;
    }
}
