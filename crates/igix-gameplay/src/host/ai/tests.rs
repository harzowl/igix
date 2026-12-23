//! Unit tests for AI script setting and activation application.

use crate::player::WorldVector;
use crate::systems::{
    AiAction, AiActionTarget, AiAgent, AiAgentState, AiCombatConfig, AiPerception,
    AiScriptSettings, NavigationGraph, NavigationPatrolCommand, NavigationPatrolStep,
};
use crate::tests::fixtures::{manifest_args, recorded};
use crate::tests::navigation::mission_with_graph;

use super::super::ai_tasks::{AiTaskKind, AiTaskTarget, AiTaskTargets};
use super::ordering::apply_patrol_action;
use super::{
    apply_ai_actions, apply_fire_order, apply_script_settings, apply_task_activation,
    plan_patrol_route,
};

/// Creates one baseline test AI agent.
fn test_agent() -> AiAgent {
    test_agent_with_graph(-1)
}

/// Creates one test AI agent bound to the supplied navigation graph.
fn test_agent_with_graph(graph_id: i32) -> AiAgent {
    let perception = AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 30.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    };

    let core = crate::systems::ai::AiAgentCore::new(1, 1, 0.0)
        .graph_id(graph_id)
        .build();

    AiAgent::new(core, WorldVector::ZERO, perception).build()
}

/// Builds the empty navigation graph for tests without map data.
fn test_navigation() -> NavigationGraph {
    let mission =
        igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
            .expect("mission");

    NavigationGraph::from_mission(&mission)
}

/// Builds the shared test navigation graph with reachable, view and stair nodes.
fn graph_navigation() -> NavigationGraph {
    NavigationGraph::from_mission(&mission_with_graph())
}

#[test]
fn script_settings_update_agent_vision_defense_and_death_animation() {
    let mut agent = test_agent();
    let settings = AiScriptSettings {
        core: crate::systems::ai_script::settings::AiScriptSettingsCore {
            invulnerability: 1,
            instant_death: true,
            death_animation: 85,
            ..Default::default()
        },
        view: crate::systems::ai_script::settings::AiScriptSettingsView {
            view_length: 51_200.0,
            view_gamma_radians: std::f64::consts::FRAC_PI_4,
            view_alpha_radians: std::f64::consts::FRAC_PI_6,
        },
        ..AiScriptSettings::default()
    };

    apply_script_settings(&mut agent, Some(settings));

    assert_eq!(agent.script.script_invulnerability, 1);
    assert!(agent.script.script_instant_death);
    assert_eq!(agent.vitals.death_animation_id, 85);
    assert!((agent.perception.sight_range - 12.5).abs() < 1.0e-6);
    assert!((agent.perception.cone_half_angle_degrees - 45.0).abs() < 1.0e-6);
    assert!((agent.perception.aim_tolerance_degrees - 45.0).abs() < 1.0e-6);

    let views = agent.script.perception_views.expect("perception views");
    assert!((views.primary.pitch_half_angle_degrees - 30.0).abs() < 1.0e-6);

    agent.enter_dead();
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.core.animation.clip_id, 85);
}

#[test]
fn script_secondary_and_alarm_view_settings_update_perception() {
    let mut agent = test_agent();
    let settings = AiScriptSettings {
        alarm: crate::systems::ai_script::settings::AiScriptSettingsAlarm {
            alarm_view_length: 204_800.0,
            ..Default::default()
        },
        secondary_view: crate::systems::ai_script::settings::AiScriptSettingsSecondary {
            secondary_view_length: 81_920.0,
            secondary_alarm_view_length: 163_840.0,
            secondary_view_alpha_radians: std::f64::consts::FRAC_PI_3,
            secondary_view_gamma_radians: std::f64::consts::FRAC_PI_2,
        },
        ..AiScriptSettings::default()
    };

    apply_script_settings(&mut agent, Some(settings));

    let views = agent.script.perception_views.expect("perception views");
    assert_eq!(views.primary.alarm_range, 50.0);
    assert_eq!(views.secondary.normal_range, 20.0);
    assert_eq!(views.secondary.alarm_range, 40.0);
    assert!((views.secondary.pitch_half_angle_degrees - 60.0).abs() < 1.0e-6);
    assert!((views.secondary.yaw_half_angle_degrees - 90.0).abs() < 1.0e-6);
}

#[test]
fn perception_uses_secondary_static_cone_outside_primary_yaw() {
    let mut agent = test_agent();
    let views = crate::systems::ai_types::AiPerceptionViews {
        primary: crate::systems::ai_types::AiViewCone {
            pitch_half_angle_degrees: 45.0,
            yaw_half_angle_degrees: 20.0,
            normal_range: 30.0,
            alarm_range: 30.0,
        },
        secondary: crate::systems::ai_types::AiViewCone {
            pitch_half_angle_degrees: 45.0,
            yaw_half_angle_degrees: 80.0,
            normal_range: 10.0,
            alarm_range: 10.0,
        },
    };
    agent.script.perception_views = Some(views);

    let target = crate::systems::PerceptionCandidate {
        id: 11,
        team: 2,
        has_line_of_sight: true,
        position: WorldVector::horizontal(5.0, 1.0),
    };

    assert_eq!(agent.perceive([&target], 1), Some(11));
}

#[test]
fn script_settings_gate_damage_and_select_death_animation() {
    let mut agent = test_agent();

    agent.script.script_invulnerability = 1;
    assert!(!agent.apply_damage(2.0));
    assert_eq!(agent.state, AiAgentState::Idle);
    assert_eq!(agent.core.health, 1.0);

    agent.script.script_invulnerability = 0;
    agent.script.script_instant_death = true;
    agent.vitals.death_animation_id = 85;
    assert!(agent.apply_damage(0.05));
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.core.health, 0.0);
    assert_eq!(agent.core.animation.clip_id, 85);
}

#[test]
fn task_activation_moves_to_loaded_switch_target() {
    let mut targets = AiTaskTargets::new();
    let position = WorldVector::horizontal(4.0, 2.0);

    targets.insert(
        1200,
        AiTaskTarget {
            kind: AiTaskKind::Switch,
            position,
        },
    );

    let mut agent = test_agent();

    apply_task_activation(&mut agent, &targets, 1200, 1);

    assert_eq!(agent.activation.activation_task_id, Some(1200));
    assert_eq!(agent.activation.activation_position, Some(position));
    assert_eq!(agent.core.destination, Some(position));
    assert!(agent.core.move_run);
    assert_eq!(agent.state, AiAgentState::Alert);
}

#[test]
fn fire_at_task_faces_loaded_task_position() {
    let mut targets = AiTaskTargets::new();
    let position = WorldVector::horizontal(3.0, 4.0);

    targets.insert(
        204,
        AiTaskTarget {
            kind: AiTaskKind::Target,
            position,
        },
    );

    let mut agent = test_agent();
    let navigation = test_navigation();

    apply_fire_order(
        &mut agent,
        &navigation,
        &targets,
        15,
        AiActionTarget::Task { task_id: 204 },
    );

    assert!(agent.core.ready_to_fire);
    assert_eq!(agent.fire.fire_aim_ticks, 15);
    assert_eq!(agent.fire.fire_target_position, Some(position));
    assert!((agent.core.yaw_degrees - 3.0_f64.atan2(4.0).to_degrees()).abs() < 1.0e-6);
}

#[test]
fn unhandled_script_actions_do_not_infer_agent_state() {
    let navigation = test_navigation();
    let targets = AiTaskTargets::new();
    let actions = vec![
        AiAction::Stunned {
            duration_seconds: 1.0,
            extra: 0,
        },
        AiAction::KickGrenade { extra: 0 },
        AiAction::PlaySound {
            sound: "test".to_owned(),
            global: 0,
            extra: 0,
        },
    ];
    let mut agent = test_agent();
    let initial_state = agent.state;

    apply_ai_actions(&mut agent, &actions, &navigation, &targets);

    assert_eq!(agent.state, initial_state);
    assert_eq!(agent.core.destination, None);
    assert_eq!(agent.script.pending_sounds.len(), 1);
    assert_eq!(agent.script.pending_sounds[0].sound, "test");
    assert_eq!(agent.script.pending_sounds[0].position, agent.position);
    assert!(!agent.script.pending_sounds[0].global);
}

#[test]
fn scripted_fall_flat_requires_distance_and_non_stair_node() {
    let navigation = graph_navigation();
    let targets = AiTaskTargets::new();
    let config = AiCombatConfig {
        ai_combat_combat: crate::systems::ai_combat::config::AiCombatCombat {
            combat_lie_down_min_distance_metres: 5.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let action = |x: f32| AiAction::FallFlat {
        duration_seconds: 0.5,
        extra: 0,
        event_position: WorldVector::horizontal(f64::from(x), 0.0),
    };

    let mut far = test_agent_with_graph(7);
    far.position = WorldVector::horizontal(1.0, 0.0);
    far.combat.weapon_state.config = Some(config);
    apply_ai_actions(&mut far, &[action(11.0)], &navigation, &targets);
    assert_eq!(far.combat.weapon_state.prone_ticks_remaining, 15);

    let mut close = test_agent_with_graph(7);
    close.position = WorldVector::horizontal(1.0, 0.0);
    close.combat.weapon_state.config = Some(config);
    apply_ai_actions(&mut close, &[action(2.0)], &navigation, &targets);
    assert_eq!(close.combat.weapon_state.prone_ticks_remaining, 0);

    let mut stair = test_agent_with_graph(7);
    stair.position = WorldVector::horizontal(21.0, 0.0);
    stair.combat.weapon_state.config = Some(config);
    apply_ai_actions(&mut stair, &[action(31.0)], &navigation, &targets);
    assert_eq!(stair.combat.weapon_state.prone_ticks_remaining, 0);
}

#[test]
fn scripted_run_panicking_routes_beyond_threshold() {
    let navigation = graph_navigation();
    let targets = AiTaskTargets::new();
    let panic = |threshold: f32, event_x: f64| AiAction::RunPanicking {
        threshold,
        extra: 0,
        event_position: WorldVector::horizontal(event_x, 0.0),
    };

    let mut agent = test_agent_with_graph(7);
    agent.position = WorldVector::horizontal(1.0, 0.0);
    apply_ai_actions(&mut agent, &[panic(5.0, 2.0)], &navigation, &targets);
    assert!(agent.combat.weapon_state.panic_active);
    assert!(agent.core.move_run);
    assert_eq!(agent.path.path_nodes, vec![2]);
    assert_eq!(
        agent.core.destination,
        Some(WorldVector::horizontal(11.0, 0.0))
    );

    let mut far = test_agent_with_graph(7);
    far.position = WorldVector::horizontal(1.0, 0.0);
    apply_ai_actions(&mut far, &[panic(5.0, 11.0)], &navigation, &targets);
    assert!(!far.combat.weapon_state.panic_active);
    assert_eq!(far.core.destination, None);

    let mut unreachable = test_agent_with_graph(7);
    unreachable.position = WorldVector::horizontal(1.0, 0.0);
    apply_ai_actions(&mut unreachable, &[panic(10.0, 2.0)], &navigation, &targets);
    assert!(!unreachable.combat.weapon_state.panic_active);
    assert_eq!(unreachable.core.destination, None);
}

#[test]
fn patrol_action_applies_loaded_start_animation_clip() {
    let navigation = graph_navigation();
    let mut agent = test_agent_with_graph(7);

    apply_patrol_action(&mut agent, &navigation, 2417);

    assert_eq!(agent.core.animation.clip_id, 240);
    assert_eq!(agent.state, AiAgentState::Patrol);
    assert_eq!(agent.patrol.patrol_path.len(), 9);
}

#[test]
fn patrol_commands_apply_animation_crouch_delay_look_and_move() {
    let navigation = graph_navigation();
    let mut agent = test_agent_with_graph(7);
    let steps = vec![
        NavigationPatrolStep {
            command: NavigationPatrolCommand::Animation { clip_id: 12 },
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::Crouch,
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::Delay { ticks: 2 },
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::End,
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::SetSpeed { parameter: 4 },
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::LookAtNode { node_id: 2 },
        },
        NavigationPatrolStep {
            command: NavigationPatrolCommand::Move {
                node_id: 2,
                run: true,
            },
        },
    ];

    agent.state = AiAgentState::Patrol;
    agent.set_patrol_path(steps);
    plan_patrol_route(&mut agent, &navigation);

    assert_eq!(agent.core.animation.clip_id, 12);
    assert!(agent.patrol.patrol_crouched);
    assert_eq!(agent.patrol.patrol_wait_ticks, 2);
    assert!(agent.core.destination.is_none());

    plan_patrol_route(&mut agent, &navigation);
    assert_eq!(agent.patrol.patrol_wait_ticks, 1);

    plan_patrol_route(&mut agent, &navigation);
    assert_eq!(agent.patrol.patrol_wait_ticks, 0);
    assert!(!agent.patrol.patrol_crouched);
    assert_eq!(agent.core.destination, navigation.node_position(7, 2));
    assert_eq!(agent.core.yaw_degrees, 90.0);
}

#[test]
fn patrol_quit_command_clears_path_and_returns_to_idle() {
    let navigation = graph_navigation();
    let mut agent = test_agent_with_graph(7);

    agent.state = AiAgentState::Patrol;
    agent.patrol.patrol_crouched = true;
    agent.set_patrol_path(vec![NavigationPatrolStep {
        command: NavigationPatrolCommand::Quit,
    }]);
    plan_patrol_route(&mut agent, &navigation);

    assert_eq!(agent.state, AiAgentState::Idle);
    assert!(agent.patrol.patrol_path.is_empty());
    assert!(!agent.patrol.patrol_crouched);
    assert!(agent.core.destination.is_none());
}
