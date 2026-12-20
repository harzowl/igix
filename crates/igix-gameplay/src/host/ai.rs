//! Mission AI script seeding, action application and order advancement.

use crate::error::GameplayError;
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiEvasiveAction, AiScriptEventType, AiScriptRuntime,
    AiScriptSettings, NavigationGraph, advance_evasive,
};

/// Dispatches initial create and idle script events for active AI agents.
pub(super) fn seed_ai_scripts(
    agents: &mut [AiAgent],
    scripts: &mut AiScriptRuntime,
    navigation: &NavigationGraph,
) -> Result<(), GameplayError> {
    for (index, agent) in agents.iter_mut().enumerate() {
        if agent.state == AiAgentState::Dead {
            continue;
        }

        seed_agent_script(agent, scripts, index, navigation)?;
    }

    Ok(())
}

/// Dispatches create and idle script events for one activated agent.
pub(super) fn seed_agent_script(
    agent: &mut AiAgent,
    scripts: &mut AiScriptRuntime,
    index: usize,
    navigation: &NavigationGraph,
) -> Result<(), GameplayError> {
    let position = agent.position;

    for event_type in [AiScriptEventType::Create, AiScriptEventType::Idle] {
        dispatch_agent_event(agent, index, scripts, navigation, event_type, position)?;
    }

    Ok(())
}

/// Dispatches one AI script event, applies actions and refreshes script settings.
pub(super) fn dispatch_agent_event(
    agent: &mut AiAgent,
    index: usize,
    scripts: &mut AiScriptRuntime,
    navigation: &NavigationGraph,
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

    apply_ai_actions(agent, &actions, navigation);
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
) {
    for action in actions {
        apply_ai_action(agent, action, navigation);
    }
}

/// Applies one queued AI script action to agent state fields.
fn apply_ai_action(agent: &mut AiAgent, action: &AiAction, navigation: &NavigationGraph) {
    match action {
        AiAction::Dead { .. } => agent.enter_dead(),
        AiAction::Patrol { node_id, .. } => {
            apply_patrol_action(agent, navigation, *node_id);
        }
        AiAction::MoveToNode { node_id, run, .. } => {
            apply_node_order(agent, navigation, *node_id, *run);
        }
        AiAction::MoveToEvent { event_position, .. } => {
            agent.clear_route();
            agent.clear_patrol_path();
            agent.set_destination(*event_position);
            enter_passive_patrol(agent);
        }
        AiAction::LookAtEvent { event_position, .. } => agent.face_point(*event_position),
        AiAction::Idle { .. } => enter_idle(agent),
        AiAction::Combat { .. } | AiAction::SetCombat { .. } => enter_engage(agent),
        AiAction::FireAt {
            target, aim_ticks, ..
        } => apply_fire_order(agent, navigation, *aim_ticks, target_node_id(*target)),
        AiAction::PlayAnimation { clip_id, .. } => agent.animation_clip_id = *clip_id,
        AiAction::PlaySound { .. } => {}
        _ if agent.state != AiAgentState::Dead => agent.state = AiAgentState::Alert,
        _ => {}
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
    agent.set_patrol_path(steps.to_vec());
    enter_passive_patrol(agent);
}

/// Records one graph patrol node and installs its resolved route when present.
fn apply_node_order(agent: &mut AiAgent, navigation: &NavigationGraph, node_id: i32, run: bool) {
    if node_id >= 0 && !agent.patrol_nodes.contains(&node_id) {
        agent.patrol_nodes.push(node_id);
    }

    agent.clear_route();
    agent.clear_patrol_path();

    if let Some((nodes, destination)) = resolve_route(agent, navigation, node_id) {
        agent.set_route(nodes, destination, run);
    }

    enter_passive_patrol(agent);
}

/// Resolves a complete node route including a direct target when already at it.
fn resolve_route(
    agent: &AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
) -> Option<(Vec<i32>, WorldVector)> {
    let route = navigation.route_to_node(agent.graph_id, agent.position, node_id)?;

    if let Some(first) = route.first() {
        let nodes = route.iter().map(|waypoint| waypoint.node_id).collect();

        return Some((nodes, first.position));
    }

    Some((
        vec![node_id],
        navigation.node_position(agent.graph_id, node_id)?,
    ))
}

/// Enters patrol state when the agent is neither dead nor engaged.
fn enter_passive_patrol(agent: &mut AiAgent) {
    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Patrol;
    }
}

/// Enters idle state when the agent is neither dead nor engaged.
fn enter_idle(agent: &mut AiAgent) {
    if agent.state != AiAgentState::Dead && agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Idle;
    }
}

/// Enters engage state when the agent is alive.
fn enter_engage(agent: &mut AiAgent) {
    if agent.state != AiAgentState::Dead {
        agent.state = AiAgentState::Engage;
    }
}

/// Arms one fire order and initially faces a resolved node target.
fn apply_fire_order(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    aim_ticks: i32,
    target_node: Option<i32>,
) {
    enter_engage(agent);

    if agent.state == AiAgentState::Dead {
        return;
    }

    agent.ready_to_fire = true;
    agent.arm_fire(aim_ticks, target_node);

    if let Some(node_id) = target_node
        && let Some(position) = navigation.node_position(agent.graph_id, node_id)
    {
        agent.face_point(position);
    }
}

/// Returns the numeric node id carried by one fire target when present.
fn target_node_id(target: crate::systems::AiActionTarget) -> Option<i32> {
    match target {
        crate::systems::AiActionTarget::Node { node_id } => Some(node_id),
        crate::systems::AiActionTarget::Task { .. } => None,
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

    if let Some(node_id) = agent.fire_target_node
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
    let Some((nodes, destination)) = resolve_route(agent, navigation, node_id) else {
        return;
    };

    agent.clear_route();
    agent.clear_patrol_path();
    agent.set_route(nodes, destination, true);
}

/// Plans the current authored patrol step into a concrete graph route.
fn plan_patrol_route(agent: &mut AiAgent, navigation: &NavigationGraph) {
    let Some(step) = agent.current_patrol_step() else {
        return;
    };
    let Some((nodes, destination)) = resolve_route(agent, navigation, step.node_id) else {
        agent.clear_route();
        agent.clear_patrol_path();

        return;
    };

    agent.set_route(nodes, destination, step.run);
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

    if agent.state == AiAgentState::Patrol && agent.current_patrol_step().is_some() {
        agent.advance_patrol_step();
    }
}

#[cfg(test)]
mod tests {
    use crate::player::WorldVector;
    use crate::systems::{
        AiAgent, AiAgentState, AiPerception, AiScriptSettings, apply_agent_damage,
    };

    use super::apply_script_settings;

    fn test_agent() -> AiAgent {
        let perception = AiPerception {
            cone_half_angle_degrees: 45.0,
            sight_range: 30.0,
            hearing_range: 20.0,
            aim_tolerance_degrees: 15.0,
        };

        AiAgent::new(1, 1, WorldVector::new(0.0, 0.0, 0.0), 0.0, perception)
    }

    #[test]
    fn script_settings_update_agent_vision_defense_and_death_animation() {
        let mut agent = test_agent();
        let settings = AiScriptSettings {
            invulnerability: 1,
            instant_death: true,
            death_animation: 85,
            view_length: 51_200.0,
            view_gamma_radians: std::f64::consts::FRAC_PI_4,
            view_alpha_radians: std::f64::consts::FRAC_PI_6,
            ..AiScriptSettings::default()
        };

        apply_script_settings(&mut agent, Some(settings));

        assert_eq!(agent.script_invulnerability, 1);
        assert!(agent.script_instant_death);
        assert_eq!(agent.death_animation_id, 85);
        assert!((agent.perception.sight_range - 12.5).abs() < 1.0e-6);
        assert!((agent.perception.cone_half_angle_degrees - 45.0).abs() < 1.0e-6);
        assert!((agent.perception.aim_tolerance_degrees - 30.0).abs() < 1.0e-6);

        agent.enter_dead();
        assert_eq!(agent.state, AiAgentState::Dead);
        assert_eq!(agent.animation_clip_id, 85);
    }

    #[test]
    fn script_settings_gate_damage_and_select_death_animation() {
        let mut agent = test_agent();

        agent.script_invulnerability = 1;
        assert!(!apply_agent_damage(&mut agent, 2.0));
        assert_eq!(agent.state, AiAgentState::Idle);
        assert_eq!(agent.health, 1.0);

        agent.script_invulnerability = 0;
        agent.script_instant_death = true;
        agent.death_animation_id = 85;
        assert!(apply_agent_damage(&mut agent, 0.05));
        assert_eq!(agent.state, AiAgentState::Dead);
        assert_eq!(agent.health, 0.0);
        assert_eq!(agent.animation_clip_id, 85);
    }
}
