//! Mission AI script seeding, action application and order advancement.

use crate::error::GameplayError;
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiEvasiveAction, AiScriptEventType, AiScriptRuntime,
    AiScriptSettings, AiSoundAction, NavigationGraph,
};

use super::ai_tasks::AiTaskTargets;
use actions::{apply_fall_flat, apply_run_panicking};

mod actions;
mod ordering;

use ordering::{
    ResolvedRoute, apply_fire_order, apply_node_order, apply_patrol_action, enter_engage,
    enter_idle, enter_passive_patrol, install_node_route,
};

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
        agent.core.yaw_degrees,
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

    let mut views = agent.script.perception_views.unwrap_or_default();

    apply_primary_view_settings(&mut agent.perception, &mut views, &settings);
    apply_secondary_view_settings(&mut views, &settings);
    agent.script.perception_views = Some(views);

    agent.script.script_invulnerability = settings.core.invulnerability;
    agent.script.script_instant_death = settings.core.instant_death;
    agent.vitals.death_animation_id = settings.core.death_animation;

    if agent.state == AiAgentState::Dead && agent.vitals.death_animation_id >= 0 {
        agent.core.animation.clip_id = agent.vitals.death_animation_id;
    }
}

/// Applies loaded primary and alarm view settings to one agent.
fn apply_primary_view_settings(
    perception: &mut crate::systems::ai_types::AiPerception,
    views: &mut crate::systems::ai_types::AiPerceptionViews,
    settings: &AiScriptSettings,
) {
    if settings.view.view_length > 0.0 {
        let range = settings.view.view_length / 4096.0;

        views.primary.normal_range = range;
        perception.sight_range = range;
    }

    if settings.view.view_gamma_radians > 0.0 {
        let yaw = settings.view.view_gamma_radians.to_degrees();

        views.primary.yaw_half_angle_degrees = yaw;
        perception.cone_half_angle_degrees = yaw;
    }

    if settings.view.view_alpha_radians > 0.0 {
        let pitch = settings.view.view_alpha_radians.to_degrees();

        views.primary.pitch_half_angle_degrees = pitch;

        // Retains the legacy aim field update until the retail aim solver is
        // recovered; the authored alpha value is the vertical view limit.
        perception.aim_tolerance_degrees = pitch;
    }

    if settings.alarm.alarm_view_length > 0.0 {
        views.primary.alarm_range = settings.alarm.alarm_view_length / 4096.0;
    }
}

/// Applies loaded secondary normal, alarm and angle settings to one agent.
fn apply_secondary_view_settings(
    views: &mut crate::systems::ai_types::AiPerceptionViews,
    settings: &AiScriptSettings,
) {
    let secondary = &settings.secondary_view;

    if secondary.secondary_view_length > 0.0 {
        views.secondary.normal_range = secondary.secondary_view_length / 4096.0;
    }

    if secondary.secondary_alarm_view_length > 0.0 {
        views.secondary.alarm_range = secondary.secondary_alarm_view_length / 4096.0;
    }

    if secondary.secondary_view_alpha_radians > 0.0 {
        views.secondary.pitch_half_angle_degrees =
            secondary.secondary_view_alpha_radians.to_degrees();
    }

    if secondary.secondary_view_gamma_radians > 0.0 {
        views.secondary.yaw_half_angle_degrees =
            secondary.secondary_view_gamma_radians.to_degrees();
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
            agent.combat.weapon_state.panic_active = false;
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
        AiAction::PlayAnimation { clip_id, .. } => apply_ai_animation(agent, *clip_id),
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
        AiAction::PlaySound { sound, global, .. } => queue_ai_sound_action(agent, sound, *global),
        AiAction::Stunned { .. } | AiAction::KickGrenade { .. } => {}
    }
}

/// Activates one scripted AI animation clip from its first requested tick.
fn apply_ai_animation(agent: &mut AiAgent, clip_id: i32) {
    if agent.core.animation.clip_id != clip_id {
        agent.core.animation.clip_id = clip_id;
        agent.core.animation.elapsed_seconds = 0.0;
    }
}

/// Stores one named AI script sound request for later host playback.
fn queue_ai_sound_action(agent: &mut AiAgent, sound: &str, global: i32) {
    let trimmed = sound.trim();

    if trimmed.is_empty() {
        return;
    }

    agent.script.pending_sounds.push(AiSoundAction {
        sound: trimmed.to_owned(),
        global: global != 0,
        position: agent.position,
    });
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
    agent.combat.weapon_state.panic_active = false;
    agent.clear_patrol_path();
    agent.activation.activation_task_id = Some(task_id);
    agent.activation.activation_position = Some(target.position);
    agent.core.move_run = run_mode != 0;
    agent.set_destination(target.position);

    if agent.state != AiAgentState::Engage {
        agent.state = AiAgentState::Alert;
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

    advance_order_timing(agent, delta_seconds);
    face_fire_target(agent, navigation);

    if let Some(action) = agent.advance_evasive() {
        if action.moves() {
            plan_evasive_cover(agent, navigation, action);
        } else {
            agent.clear_route();
            agent.core.destination = None;
        }
    }

    if agent.current_route_node().is_none() && agent.state == AiAgentState::Patrol {
        plan_patrol_route(agent, navigation);
    }

    advance_route_order(agent, navigation, delta_seconds, world)
}

/// Advances scripted animation timing and prone counters for one order tick.
fn advance_order_timing(agent: &mut AiAgent, delta_seconds: f64) {
    if agent.core.animation.clip_id >= 0 {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds as f32
        } else {
            0.0
        };

        agent.core.animation.elapsed_seconds += delta;
    }

    if agent.combat.weapon_state.prone_ticks_remaining > 0 {
        agent.combat.weapon_state.prone_ticks_remaining -= 1;
    }
}

/// Advances the current route node or falls back to the normal order step.
fn advance_route_order(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    delta_seconds: f64,
    world: &CollisionWorld,
) -> bool {
    let Some(node_id) = agent.current_route_node() else {
        return agent.advance_order(delta_seconds, world);
    };
    let Some(position) = navigation.node_position(agent.core.graph_id, node_id) else {
        agent.clear_route();
        agent.combat.weapon_state.panic_active = false;
        agent.core.destination = None;

        return agent.advance_order(delta_seconds, world);
    };

    agent.set_destination(position);

    let fired = agent.advance_order(delta_seconds, world);

    advance_route_progress(agent, navigation, position);

    fired
}

/// Faces the scripted fire target position or node when one is present.
fn face_fire_target(agent: &mut AiAgent, navigation: &NavigationGraph) {
    if let Some(position) = agent.fire.fire_target_position {
        agent.face_point(position);
    } else if let Some(node_id) = agent.fire.fire_target_node
        && let Some(position) = navigation.node_position(agent.core.graph_id, node_id)
    {
        agent.face_point(position);
    }
}

/// Routes one evasive rolling agent to the best authored cover node.
fn plan_evasive_cover(agent: &mut AiAgent, navigation: &NavigationGraph, _action: AiEvasiveAction) {
    let Some(config) = agent.combat.weapon_state.config else {
        return;
    };
    let Some(threat) = agent.target.target_position else {
        return;
    };
    let Some(node_id) = navigation.cover_node(
        agent.core.graph_id,
        agent.position,
        threat,
        f64::from(config.ai_combat_combat.combat_tracking_distance_metres),
    ) else {
        return;
    };
    let Some(route) = ResolvedRoute::resolve(agent, navigation, node_id) else {
        return;
    };

    agent.clear_route();
    agent.clear_patrol_path();
    agent.set_route(route.nodes, route.destination, true);
}

/// Plans the current authored patrol command sequence into patrol state.
fn plan_patrol_route(agent: &mut AiAgent, navigation: &NavigationGraph) {
    let step_count = agent.patrol.patrol_path.len();

    if step_count == 0 {
        return;
    }

    for _ in 0..step_count {
        if plan_patrol_step(agent, navigation) {
            return;
        }

        if agent.state != AiAgentState::Patrol || agent.current_patrol_step().is_none() {
            return;
        }
    }
}

/// Applies one decoded patrol command and reports whether to stop this tick.
fn plan_patrol_step(agent: &mut AiAgent, navigation: &NavigationGraph) -> bool {
    let Some(step) = agent.current_patrol_step() else {
        return true;
    };

    match step.command {
        crate::systems::NavigationPatrolCommand::Move { node_id, run } => {
            plan_patrol_move(agent, navigation, node_id, run)
        }
        crate::systems::NavigationPatrolCommand::Animation { clip_id } => {
            apply_ai_animation(agent, clip_id);
            agent.advance_patrol_step();

            false
        }
        crate::systems::NavigationPatrolCommand::Delay { ticks } => plan_patrol_delay(agent, ticks),
        crate::systems::NavigationPatrolCommand::Crouch => {
            agent.patrol.patrol_crouched = true;
            agent.advance_patrol_step();

            false
        }
        crate::systems::NavigationPatrolCommand::LookAtNode { node_id } => {
            if let Some(position) = navigation.node_position(agent.core.graph_id, node_id) {
                agent.face_point(position);
            }

            agent.advance_patrol_step();

            false
        }
        crate::systems::NavigationPatrolCommand::End => {
            agent.advance_patrol_step();

            false
        }
        crate::systems::NavigationPatrolCommand::Quit => {
            terminate_patrol(agent);

            true
        }
        crate::systems::NavigationPatrolCommand::SetSpeed { .. } => {
            agent.advance_patrol_step();

            false
        }
    }
}

/// Resolves and installs one authored walk/run patrol route.
fn plan_patrol_move(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    node_id: i32,
    run: bool,
) -> bool {
    agent.patrol.patrol_crouched = false;

    let Some(route) = ResolvedRoute::resolve(agent, navigation, node_id) else {
        terminate_patrol(agent);

        return true;
    };

    agent.set_route(route.nodes, route.destination, run);

    true
}

/// Advances one authored patrol delay command.
fn plan_patrol_delay(agent: &mut AiAgent, ticks: i32) -> bool {
    if agent.patrol.patrol_wait_ticks > 0 {
        agent.patrol.patrol_wait_ticks -= 1;

        if agent.patrol.patrol_wait_ticks > 0 {
            return true;
        }

        agent.advance_patrol_step();

        return false;
    }

    if ticks > 0 {
        agent.patrol.patrol_wait_ticks = ticks;

        return true;
    }

    agent.advance_patrol_step();

    false
}

/// Stops the active patrol path and returns the agent to idle state.
fn terminate_patrol(agent: &mut AiAgent) {
    agent.clear_route();
    agent.clear_patrol_path();
    agent.core.destination = None;

    if agent.state == AiAgentState::Patrol {
        agent.state = AiAgentState::Idle;
    }
}

/// Advances or clears a route cursor after one movement step.
fn advance_route_progress(
    agent: &mut AiAgent,
    navigation: &NavigationGraph,
    waypoint: WorldVector,
) {
    if agent.core.destination.is_some() {
        return;
    }

    let remaining = waypoint.minus(agent.position).horizontal_length();

    if remaining > ROUTE_ARRIVAL_DISTANCE {
        agent.clear_route();
        agent.combat.weapon_state.panic_active = false;
        agent.clear_patrol_path();

        return;
    }

    if let Some(next) = agent.advance_route()
        && let Some(position) = navigation.node_position(agent.core.graph_id, next)
    {
        agent.set_destination(position);

        return;
    }

    agent.clear_route();
    agent.combat.weapon_state.panic_active = false;

    if agent.state == AiAgentState::Patrol && agent.current_patrol_step().is_some() {
        agent.advance_patrol_step();
    }
}

#[cfg(test)]
mod tests;

impl super::GameplaySession {
    /// Queues host sound requests emitted by AI script actions since the last call.
    pub(super) fn queue_pending_ai_sounds(&mut self) {
        let sounds: Vec<AiSoundAction> = self
            .state
            .dynamic_state
            .ai
            .iter_mut()
            .flat_map(|agent| agent.script.pending_sounds.drain(..))
            .collect();

        for sound in sounds {
            self.queue_effect_sound(&sound.sound, sound.position, sound.global);
        }
    }
}
