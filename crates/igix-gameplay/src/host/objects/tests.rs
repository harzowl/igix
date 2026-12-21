//! Unit and corpus tests for native object behavior and AI task activation.

use crate::coords::{MissionOriginExt, RawPositionExt};
use crate::systems::{AiAction, AiScriptEventType};
use igix_task::Scalar;

use super::AiTaskKind;
use crate::tests::fixtures::corpus_session;

/// Builds one raw z-up position for area geometry tests.
fn raw_position(x: f64, y: f64, z: f64) -> igix_core::RawPosition {
    igix_core::RawPosition { x, y, z }
}

/// Finds the first agent whose script settings satisfy a predicate.
fn find_agent_index(
    session: &crate::host::GameplaySession,
    predicate: impl Fn(&crate::systems::AiScriptSettings) -> bool,
) -> usize {
    (0..session.state.dynamic_state.ai.len())
        .find(|index| {
            session
                .ai_script_settings(*index)
                .is_some_and(|settings| predicate(&settings))
        })
        .expect("matching agent")
}

/// Moves one agent onto a target position and advances its activation.
fn place_and_activate(
    session: &mut crate::host::GameplaySession,
    index: usize,
    position: crate::player::WorldVector,
) {
    session.state.dynamic_state.ai[index].position = position;
    session.state.dynamic_state.ai[index].core.destination = None;
    session
        .advance_ai_activation(index)
        .expect("activate agent");
}

/// Resolves the authored center of the level1 `AreaActivate_200` task box.
fn area_activation_center(session: &crate::host::GameplaySession) -> crate::player::WorldVector {
    let area = session
        .session_mission
        .mission
        .world_state
        .raw_tasks
        .iter()
        .find(|task| {
            task.task_id == 200
                && matches!(
                    &task.arguments[1],
                    igix_qvm::Value::String { text } if text == "AreaActivate"
                )
        })
        .expect("AreaActivate_200");
    let coordinate = |index: usize| match &area.arguments[index] {
        igix_qvm::Value::Int { value } => f64::from(*value),
        igix_qvm::Value::Float { value } => f64::from(*value),
        _ => 0.0,
    };
    let origin = session.session_mission.mission.mission_origin_engine();

    raw_position(coordinate(3), coordinate(4), coordinate(5)).raw_to_local(origin)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_alarm_changes_reach_configured_ai_scripts() {
    let mut session = corpus_session("location0/level1");
    let index = find_agent_index(&session, |settings| settings.alarm.alarm_control_id >= 0);
    let control_id = session
        .ai_script_settings(index)
        .expect("alarm settings")
        .alarm
        .alarm_control_id;

    session
        .apply_alarm_change(control_id, true)
        .expect("alarm on");
    assert_eq!(
        session
            .ai_script_settings(index)
            .expect("alarm settings")
            .alarm
            .alarm_control_status,
        1
    );
    session
        .apply_alarm_change(control_id, false)
        .expect("alarm off");
    assert_eq!(
        session
            .ai_script_settings(index)
            .expect("alarm settings")
            .alarm
            .alarm_control_status,
        0
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level7_gunner_script_activates_loaded_stationary_gun() {
    let mut session = corpus_session("location0/level7");
    let index = find_agent_index(&session, |settings| settings.gunner.gunner_id >= 0);
    let gunner_id = session
        .ai_script_settings(index)
        .expect("gunner settings")
        .gunner
        .gunner_id;
    let event_position = session.session_player.player.position();
    let actions = session
        .dispatch_ai_event(index, AiScriptEventType::Combat, event_position)
        .expect("dispatch combat");

    assert!(actions.iter().any(|action| {
        matches!(action, AiAction::Activate { task_id, .. } if *task_id == gunner_id)
    }));

    let target = *session
        .session_runtime
        .ai_task_targets
        .get(&gunner_id)
        .expect("loaded gunner target");

    assert_eq!(target.kind, AiTaskKind::StationaryGun);
    assert_eq!(
        session.state.dynamic_state.ai[index]
            .activation
            .activation_task_id,
        Some(gunner_id)
    );

    place_and_activate(&mut session, index, target.position);

    assert_eq!(
        session.state.dynamic_state.ai[index].core.gunner_task_id,
        Some(gunner_id)
    );
    assert_eq!(
        session
            .ai_script_settings(index)
            .expect("gunner settings")
            .gunner
            .gunner_status,
        1
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level3_alarm_switch_activation_presses_loaded_switch() {
    let mut session = corpus_session("location0/level3");
    let index = find_agent_index(&session, |settings| settings.alarm.alarm_trigger_id >= 0);
    let switch_id = session
        .ai_script_settings(index)
        .expect("alarm settings")
        .alarm
        .alarm_trigger_id;
    let event_position = session.session_player.player.position();
    let actions = session
        .dispatch_ai_event(index, AiScriptEventType::Combat, event_position)
        .expect("dispatch combat");
    let activate = actions
        .iter()
        .find(
            |action| matches!(action, AiAction::Activate { task_id, .. } if *task_id == switch_id),
        )
        .cloned()
        .expect("Activate action");
    let AiAction::Activate { task_id, .. } = activate else {
        unreachable!("filtered Activate action");
    };
    let target = *session
        .session_runtime
        .ai_task_targets
        .get(&task_id)
        .expect("loaded switch target");

    assert_eq!(target.kind, AiTaskKind::Switch);
    place_and_activate(&mut session, index, target.position);

    assert_eq!(
        session.session_flow.flow.symbol("Switch_1200.isPressed"),
        Some(Scalar::Bool { value: true })
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level6_ai_targets_include_fire_task_positions() {
    let session = corpus_session("location0/level6");
    let target = session
        .session_runtime
        .ai_task_targets
        .get(&204)
        .expect("target task 204");
    let gun = session
        .session_runtime
        .ai_task_targets
        .get(&200)
        .expect("stationary gun task 200");

    assert_eq!(target.kind, AiTaskKind::Target);
    assert_eq!(gun.kind, AiTaskKind::StationaryGun);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_area_activations_count_loaded_occupants() {
    let mut session = corpus_session("location0/level1");

    session
        .step(
            &crate::player::PlayerInput::default(),
            &[],
            &crate::player::CollisionWorld::default(),
        )
        .expect("step");
    assert_eq!(
        session.session_flow.flow.symbol("AreaActivate_306.nActive"),
        Some(Scalar::Int { value: 2 })
    );

    let center = area_activation_center(&session);
    let agent = session
        .state
        .dynamic_state
        .ai
        .iter_mut()
        .find(|agent| agent.state != crate::systems::AiAgentState::Dead)
        .expect("live agent");

    agent.position = center;
    agent.core.team = 0;
    session.publish_area_occupants();
    session.session_flow.flow.step().expect("area step");

    assert_eq!(
        session.session_flow.flow.symbol("AreaActivate_200.nActive"),
        Some(Scalar::Int { value: 1 })
    );
}
