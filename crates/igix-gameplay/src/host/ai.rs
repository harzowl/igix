//! Mission AI agent construction and script-action application.

use std::collections::HashMap;

use igix_core::EnginePosition;
use igix_mission::{MissionData, StaticModelRecord, TaskTree};

use crate::coords::{mission_origin_engine, raw_to_local};
use crate::error::GameplayError;
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiPerception, AiScriptEventType, AiScriptRuntime,
    NavigationGraph,
};

/// Builds AI agents from authored soldier placements and default perception.
pub(super) fn mission_ai_agents(
    mission: &MissionData,
    spawn: WorldVector,
    spawn_yaw: f64,
) -> Vec<AiAgent> {
    let tree = TaskTree::build(&mission.raw_tasks);
    let origin = mission_origin_engine(mission);
    let static_models: HashMap<usize, &StaticModelRecord> = mission
        .static_models
        .iter()
        .map(|record| (record.header.raw_task_index, record))
        .collect();

    mission
        .human_ai
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let soldier =
                soldier_for_ai(mission, &tree, &static_models, record.header.raw_task_index);
            let mut agent = if let Some(soldier) = soldier {
                agent_from_soldier(index, record.header.task_id, soldier, origin)
            } else {
                default_agent(index, spawn, spawn_yaw)
            }
            .with_graph_id(record.graph_id);

            if tree.has_ancestor_type(
                &mission.raw_tasks,
                record.header.raw_task_index,
                "GuardGenerator",
            ) {
                agent.state = AiAgentState::Dead;
            }

            agent
        })
        .collect()
}

/// Builds one agent from authored soldier placement fields.
fn agent_from_soldier(
    index: usize,
    ai_task_id: i32,
    soldier: &StaticModelRecord,
    origin: EnginePosition,
) -> AiAgent {
    let local = raw_to_local(
        [
            f64::from(soldier.position.x),
            f64::from(soldier.position.y),
            f64::from(soldier.position.z),
        ],
        origin,
    );
    let team = soldier.rig.map_or(1, |rig| rig.team);
    let yaw = authored_yaw_degrees(soldier.orientation.third);

    AiAgent::new(index as i32 + 1, team, local, yaw, default_perception())
        .with_source_task_ids(soldier.header.task_id, ai_task_id)
}

/// Builds a fallback agent when no authored soldier placement is paired.
fn default_agent(index: usize, spawn: WorldVector, spawn_yaw: f64) -> AiAgent {
    let offset = index as f64 * 1.5;

    AiAgent::new(
        index as i32 + 1,
        1,
        WorldVector::new(spawn.x + offset, spawn.y, spawn.z + 4.0),
        spawn_yaw,
        default_perception(),
    )
}

/// Returns the default perception limits before script overrides apply.
fn default_perception() -> AiPerception {
    AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 30.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    }
}

/// Converts an authored raw heading into the agent yaw convention.
fn authored_yaw_degrees(raw_gamma: f32) -> f64 {
    f64::from(raw_gamma).to_degrees() + 90.0
}

/// Finds the authored soldier parent of one HumanAI task.
fn soldier_for_ai<'a>(
    mission: &MissionData,
    tree: &TaskTree,
    static_models: &'a HashMap<usize, &'a StaticModelRecord>,
    ai_raw_index: usize,
) -> Option<&'a StaticModelRecord> {
    let mut cursor = tree.parent(ai_raw_index);

    while let Some(parent) = cursor {
        if let Some(record) = static_models.get(&parent)
            && record.rig.is_some()
        {
            return Some(record);
        }

        cursor = mission
            .raw_tasks
            .get(parent)
            .and_then(|_| tree.parent(parent));
    }

    None
}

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
    let yaw = agent.yaw_degrees;

    for event_type in [AiScriptEventType::Create, AiScriptEventType::Idle] {
        let actions = scripts.dispatch_event(index, event_type, position, position, yaw)?;

        apply_ai_actions(agent, &actions, navigation);
    }

    apply_script_perception(agent, scripts.settings(index));

    Ok(())
}

/// Applies script-provided vision settings to one agent perception snapshot.
fn apply_script_perception(
    agent: &mut AiAgent,
    settings: Option<crate::systems::AiScriptSettings>,
) {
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
        AiAction::Dead { .. } => {
            agent.state = AiAgentState::Dead;
            agent.ready_to_fire = false;
            agent.clear_route();
        }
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
