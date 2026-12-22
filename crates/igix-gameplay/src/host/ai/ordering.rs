//! AI patrol, order, route and engagement helpers.

use crate::player::WorldVector;
use crate::systems::{AiActionTarget, AiAgent, AiAgentState, NavigationGraph};

use super::super::ai_tasks::AiTaskTargets;

/// Starts one authored patrol path from the agent's navigation graph.
pub(super) fn apply_patrol_action(agent: &mut AiAgent, navigation: &NavigationGraph, path_id: i32) {
    if let Some(clip_id) = navigation.patrol_start_clip(path_id)
        && agent.core.animation.clip_id != clip_id
    {
        agent.core.animation.clip_id = clip_id;
        agent.core.animation.elapsed_seconds = 0.0;
    }

    let Some(steps) = navigation.patrol_path(path_id) else {
        return;
    };

    if steps.is_empty() {
        return;
    }

    agent.clear_route();
    agent.combat.weapon_state.panic_active = false;
    agent.set_patrol_path(steps.to_vec());
    enter_passive_patrol(agent);
}

/// Records one graph patrol node and installs its resolved route when present.
pub(super) fn apply_node_order(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
    run: bool,
) {
    if node_id >= 0 && !agent.patrol.patrol_nodes.contains(&node_id) {
        agent.patrol.patrol_nodes.push(node_id);
    }

    agent.combat.weapon_state.panic_active = false;

    let _ = install_node_route(agent, navigation, node_id, run);
    enter_passive_patrol(agent);
}

/// Replaces the agent route with a resolved graph-node path and run/walk mode.
pub(super) fn install_node_route(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
    run: bool,
) -> bool {
    agent.clear_route();
    agent.clear_patrol_path();

    let Some(route) = ResolvedRoute::resolve(agent, navigation, node_id) else {
        return false;
    };

    agent.set_route(route.nodes, route.destination, run);

    true
}

/// Resolved navigation node route and its destination position in metres.
pub(super) struct ResolvedRoute {
    /// Graph node ids visited in travel order.
    pub(super) nodes: Vec<i32>,

    /// Render-local destination position of the final route node.
    pub(super) destination: WorldVector,
}

/// Resolves a complete node route including a direct target when already at it.
impl ResolvedRoute {
    /// Resolves the dense navigation route from an agent position toward a target node.
    pub(super) fn resolve(
        agent: &AiAgent,
        navigation: &NavigationGraph,
        node_id: i32,
    ) -> Option<Self> {
        let route = navigation.route_to_node(agent.core.graph_id, agent.position, node_id)?;

        if let Some(first) = route.first() {
            let nodes = route.iter().map(|waypoint| waypoint.node_id).collect();

            return Some(Self {
                nodes,
                destination: first.position,
            });
        }

        Some(Self {
            nodes: vec![node_id],
            destination: navigation.node_position(agent.core.graph_id, node_id)?,
        })
    }
}

/// Enters patrol state when the agent is neither dead nor engaged.
pub(super) fn enter_passive_patrol(agent: &mut AiAgent) {
    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Patrol;
    }
}

/// Enters idle state when the agent is neither dead nor engaged.
pub(super) fn enter_idle(agent: &mut AiAgent) {
    agent.combat.weapon_state.panic_active = false;

    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Idle;
    }
}

/// Enters engage state when the agent is alive.
pub(super) fn enter_engage(agent: &mut AiAgent) {
    agent.combat.weapon_state.panic_active = false;

    if agent.state != AiAgentState::Dead {
        agent.state = AiAgentState::Engage;
    }
}

/// Arms one fire order and initially faces its resolved node or task target.
pub(super) fn apply_fire_order(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
    aim_ticks: i32,
    target: AiActionTarget,
) {
    enter_engage(agent);

    if agent.state == AiAgentState::Dead {
        return;
    }

    let target_node = target_node_id(target);
    let target_position = match target {
        AiActionTarget::Node { node_id } => navigation.node_position(agent.core.graph_id, node_id),
        AiActionTarget::Task { task_id } => targets.get(&task_id).map(|entry| entry.position),
    };

    agent.core.ready_to_fire = true;
    agent.arm_fire(aim_ticks, target_node);
    agent.fire.fire_target_position = target_position;

    if let Some(position) = target_position {
        agent.face_point(position);
    }
}

/// Returns the numeric node id carried by one fire target when present.
fn target_node_id(target: AiActionTarget) -> Option<i32> {
    match target {
        AiActionTarget::Node { node_id } => Some(node_id),
        AiActionTarget::Task { .. } => None,
    }
}
