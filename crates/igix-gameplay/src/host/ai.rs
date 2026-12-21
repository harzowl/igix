//! Mission AI script seeding, action application and order advancement.

use crate::error::GameplayError;
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiActionTarget, AiAgent, AiAgentState, AiEvasiveAction, AiScriptEventType,
    AiScriptRuntime, AiScriptSettings, NavigationGraph, advance_evasive,
};

use super::ai_tasks::AiTaskTargets;
use actions::{apply_fall_flat, apply_run_panicking};

mod actions;

/// Dispatches initial create and idle script events for active AI agents.
pub(super) fn seed_ai_scripts(
    agents: &mut [AiAgent],
    scripts: &mut AiScriptRuntime,
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
) -> Result<(), GameplayError> {
    for (index, agent) in agents.iter_mut().enumerate() {
        if agent.state == AiAgentState::Dead {
            continue;
        }

        seed_agent_script(agent, scripts, index, navigation, targets)?;
    }

    Ok(())
}

/// Dispatches create and idle script events for one activated agent.
pub(super) fn seed_agent_script(
    agent: &mut AiAgent,
    scripts: &mut AiScriptRuntime,
    index: usize,
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
) -> Result<(), GameplayError> {
    let position = agent.position;

    for event_type in [AiScriptEventType::Create, AiScriptEventType::Idle] {
        dispatch_agent_event(
            agent, index, scripts, navigation, targets, event_type, position,
        )?;
    }

    Ok(())
}

/// Dispatches one AI script event, applies actions and refreshes script settings.
pub(super) fn dispatch_agent_event(
    agent: &mut AiAgent,
    index: usize,
    scripts: &mut AiScriptRuntime,
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
    event_type: AiScriptEventType,
    event_position: WorldVector,
) -> Result<Vec<AiAction>, GameplayError> {
    let actions = scripts.dispatch_event(
        index,
        event_type,
        event_position,
        agent.position,
        agent.yaw_degrees,
    )?;

    apply_ai_actions(agent, &actions, navigation, targets);
    apply_script_settings(agent, scripts.settings(index));

    Ok(actions)
}

/// Applies script-provided perception, defense and death settings to one agent.
fn apply_script_settings(agent: &mut AiAgent, settings: Option<AiScriptSettings>) {
    let Some(settings) = settings else {
        return;
    };

    if settings.view_length > 0.0 {
        agent.perception.sight_range = settings.view_length / 4096.0;
    }

    if settings.view_gamma_radians > 0.0 {
        agent.perception.cone_half_angle_degrees = settings.view_gamma_radians.to_degrees();
    }

    if settings.view_alpha_radians > 0.0 {
        agent.perception.aim_tolerance_degrees = settings.view_alpha_radians.to_degrees();
    }

    agent.script_invulnerability = settings.invulnerability;
    agent.script_instant_death = settings.instant_death;
    agent.death_animation_id = settings.death_animation;

    if agent.state == AiAgentState::Dead && agent.death_animation_id >= 0 {
        agent.animation_clip_id = agent.death_animation_id;
    }
}

/// Applies queued script actions to one deterministic AI agent.
pub(super) fn apply_ai_actions(
    agent: &mut AiAgent,
    actions: &[AiAction],
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
) {
    for action in actions {
        apply_ai_action(agent, action, navigation, targets);
    }
}

/// Applies one queued AI script action to agent state fields.
fn apply_ai_action(
    agent: &mut AiAgent,
    action: &AiAction,
    navigation: &NavigationGraph,
    targets: &AiTaskTargets,
) {
    match action {
        AiAction::Dead { .. } => agent.enter_dead(),
        AiAction::Patrol { node_id, .. } => {
            apply_patrol_action(agent, navigation, *node_id);
        }
        AiAction::Activate {
            task_id, run_mode, ..
        } => apply_task_activation(agent, targets, *task_id, *run_mode),
        AiAction::MoveToNode { node_id, run, .. } => {
            apply_node_order(agent, navigation, *node_id, *run);
        }
        AiAction::MoveToEvent { event_position, .. } => {
            agent.clear_route();
            agent.combat.panic_active = false;
            agent.clear_patrol_path();
            agent.set_destination(*event_position);
            enter_passive_patrol(agent);
        }
        AiAction::LookAtEvent { event_position, .. } => agent.face_point(*event_position),
        AiAction::Idle { .. } => enter_idle(agent),
        AiAction::Combat { .. } | AiAction::SetCombat { .. } => enter_engage(agent),
        AiAction::FireAt {
            target, aim_ticks, ..
        } => apply_fire_order(agent, navigation, targets, *aim_ticks, *target),
        AiAction::PlayAnimation { clip_id, .. } => agent.animation_clip_id = *clip_id,
        AiAction::FallFlat {
            duration_seconds,
            event_position,
            ..
        } => apply_fall_flat(agent, navigation, *duration_seconds, *event_position),
        AiAction::RunPanicking {
            threshold,
            event_position,
            ..
        } => apply_run_panicking(agent, navigation, *threshold, *event_position),
        AiAction::PlaySound { .. } | AiAction::Stunned { .. } | AiAction::KickGrenade { .. } => {}
    }
}

/// Starts moving to and activates one loaded mission task when it is reachable.
fn apply_task_activation(
    agent: &mut AiAgent,
    targets: &AiTaskTargets,
    task_id: i32,
    run_mode: i32,
) {
    let Some(target) = targets.get(&task_id) else {
        return;
    };

    if agent.state == AiAgentState::Dead {
        return;
    }

    agent.clear_route();
    agent.combat.panic_active = false;
    agent.clear_patrol_path();
    agent.activation_task_id = Some(task_id);
    agent.activation_position = Some(target.position);
    agent.move_run = run_mode != 0;
    agent.set_destination(target.position);

    if agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Alert;
    }
}

/// Starts one authored patrol path from the agent's navigation graph.
fn apply_patrol_action(agent: &mut AiAgent, navigation: &NavigationGraph, path_id: i32) {
    let Some(steps) = navigation.patrol_path(path_id) else {
        return;
    };

    if steps.is_empty() {
        return;
    }

    agent.clear_route();
    agent.combat.panic_active = false;
    agent.set_patrol_path(steps.to_vec());
    enter_passive_patrol(agent);
}

/// Records one graph patrol node and installs its resolved route when present.
fn apply_node_order(agent: &mut AiAgent, navigation: &NavigationGraph, node_id: i32, run: bool) {
    if node_id >= 0 && !agent.patrol_nodes.contains(&node_id) {
        agent.patrol_nodes.push(node_id);
    }

    agent.combat.panic_active = false;

    let _ = install_node_route(agent, navigation, node_id, run);
    enter_passive_patrol(agent);
}

/// Replaces the agent route with a resolved graph-node path and run/walk mode.
fn install_node_route(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
    run: bool,
) -> bool {
    agent.clear_route();
    agent.clear_patrol_path();

    let Some(route) = resolve_route(agent, navigation, node_id) else {
        return false;
    };

    agent.set_route(route.nodes, route.destination, run);

    true
}

/// Resolved navigation node route and its destination position in metres.
struct ResolvedRoute {
    /// Graph node ids visited in travel order.
    nodes: Vec<i32>,

    /// Render-local destination position of the final route node.
    destination: WorldVector,
}

/// Resolves a complete node route including a direct target when already at it.
fn resolve_route(
    agent: &AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
) -> Option<ResolvedRoute> {
    let route = navigation.route_to_node(agent.graph_id, agent.position, node_id)?;

    if let Some(first) = route.first() {
        let nodes = route.iter().map(|waypoint| waypoint.node_id).collect();

        return Some(ResolvedRoute {
            nodes,
            destination: first.position,
        });
    }

    Some(ResolvedRoute {
        nodes: vec![node_id],
        destination: navigation.node_position(agent.graph_id, node_id)?,
    })
}

/// Enters patrol state when the agent is neither dead nor engaged.
fn enter_passive_patrol(agent: &mut AiAgent) {
    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Patrol;
    }
}

/// Enters idle state when the agent is neither dead nor engaged.
fn enter_idle(agent: &mut AiAgent) {
    agent.combat.panic_active = false;

    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Idle;
    }
}

/// Enters engage state when the agent is alive.
fn enter_engage(agent: &mut AiAgent) {
    agent.combat.panic_active = false;

    if agent.state != AiAgentState::Dead {
        agent.state = AiAgentState::Engage;
    }
}

/// Arms one fire order and initially faces its resolved node or task target.
fn apply_fire_order(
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
        AiActionTarget::Node { node_id } => navigation.node_position(agent.graph_id, node_id),
        AiActionTarget::Task { task_id } => targets.get(&task_id).map(|entry| entry.position),
    };

    agent.ready_to_fire = true;
    agent.arm_fire(aim_ticks, target_node);
    agent.fire_target_position = target_position;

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

/// Horizontal distance under which an agent counts as having reached a node.
const ROUTE_ARRIVAL_DISTANCE: f64 = 0.1;

/// Advances script movement, route waypoints and fire-target facing for one tick.
pub(super) fn advance_ai_order(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    delta_seconds: f64,
    world: &CollisionWorld,
) -> bool {
    if agent.state == AiAgentState::Dead {
        return false;
    }

    if agent.combat.prone_ticks_remaining > 0 {
        agent.combat.prone_ticks_remaining -= 1;
    }

    if let Some(position) = agent.fire_target_position {
        agent.face_point(position);
    } else if let Some(node_id) = agent.fire_target_node
        && let Some(position) = navigation.node_position(agent.graph_id, node_id)
    {
        agent.face_point(position);
    }

    if let Some(action) = advance_evasive(agent) {
        if action.moves() {
            plan_evasive_cover(agent, navigation, action);
        } else {
            agent.clear_route();
            agent.destination = None;
        }
    }

    if agent.current_route_node().is_none() && agent.state == AiAgentState::Patrol {
        plan_patrol_route(agent, navigation);
    }

    let Some(node_id) = agent.current_route_node() else {
        return agent.advance_order(delta_seconds, world);
    };
    let Some(position) = navigation.node_position(agent.graph_id, node_id) else {
        agent.clear_route();
        agent.combat.panic_active = false;
        agent.destination = None;

        return agent.advance_order(delta_seconds, world);
    };

    agent.set_destination(position);

    let fired = agent.advance_order(delta_seconds, world);

    advance_route_progress(agent, navigation, position);

    fired
}

/// Routes one evasive rolling agent to the best authored cover node.
fn plan_evasive_cover(agent: &mut AiAgent, navigation: &NavigationGraph, _action: AiEvasiveAction) {
    let Some(config) = agent.combat.config else {
        return;
    };
    let Some(threat) = agent.target_position else {
        return;
    };
    let Some(node_id) = navigation.cover_node(
        agent.graph_id,
        agent.position,
        threat,
        f64::from(config.combat_tracking_distance_metres),
    ) else {
        return;
    };
    let Some(route) = resolve_route(agent, navigation, node_id) else {
        return;
    };

    agent.clear_route();
    agent.clear_patrol_path();
    agent.set_route(route.nodes, route.destination, true);
}

/// Plans the current authored patrol step into a concrete graph route.
fn plan_patrol_route(agent: &mut AiAgent, navigation: &NavigationGraph) {
    let Some(step) = agent.current_patrol_step() else {
        return;
    };
    let Some(route) = resolve_route(agent, navigation, step.node_id) else {
        agent.clear_route();
        agent.clear_patrol_path();

        return;
    };

    agent.set_route(route.nodes, route.destination, step.run);
}

/// Advances or clears a route cursor after one movement step.
fn advance_route_progress(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    waypoint: WorldVector,
) {
    if agent.destination.is_some() {
        return;
    }

    let remaining = waypoint.minus(agent.position).horizontal_length();

    if remaining > ROUTE_ARRIVAL_DISTANCE {
        agent.clear_route();
        agent.combat.panic_active = false;
        agent.clear_patrol_path();

        return;
    }

    if let Some(next) = agent.advance_route()
        && let Some(position) = navigation.node_position(agent.graph_id, next)
    {
        agent.set_destination(position);

        return;
    }

    agent.clear_route();
    agent.combat.panic_active = false;

    if agent.state == AiAgentState::Patrol && agent.current_patrol_step().is_some() {
        agent.advance_patrol_step();
    }
}

#[cfg(test)]
mod tests;
