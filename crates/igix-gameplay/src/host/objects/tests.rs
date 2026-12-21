//! Unit and corpus tests for native object behavior and AI task activation.

use crate::GameplaySession;
use crate::player::WorldVector;
use crate::systems::{AiAction, AiScriptEventType};
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_task::Scalar;
use igix_test_support::corpus_root;

use super::AiTaskKind;

/// Builds one raw z-up position for area geometry tests.
fn raw_position(x: f64, y: f64, z: f64) -> igix_core::RawPosition {
    igix_core::RawPosition { x, y, z }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_alarm_changes_reach_configured_ai_scripts() {
    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission = MissionPath::parse("location0/level1").expect("mission path");
    let mut session =
        GameplaySession::load(&root, &mission, WorldVector::ZERO, 0.0).expect("level1 session");
    let index = (0..session.ai.len())
        .find(|index| {
            session
                .ai_script_settings(*index)
                .is_some_and(|settings| settings.alarm_control_id >= 0)
        })
        .expect("alarm-configured agent");
    let control_id = session
        .ai_script_settings(index)
        .expect("alarm settings")
        .alarm_control_id;

    session
        .apply_alarm_change(control_id, true)
        .expect("alarm on");
    assert_eq!(
        session
            .ai_script_settings(index)
            .expect("alarm settings")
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
            .alarm_control_status,
        0
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level7_gunner_script_activates_loaded_stationary_gun() {
    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission = MissionPath::parse("location0/level7").expect("mission path");
    let mut session =
        GameplaySession::load(&root, &mission, WorldVector::ZERO, 0.0).expect("level7 session");
    let index = (0..session.ai.len())
        .find(|index| {
            session
                .ai_script_settings(*index)
                .is_some_and(|settings| settings.gunner_id >= 0)
        })
        .expect("gunner-configured agent");
    let gunner_id = session
        .ai_script_settings(index)
        .expect("gunner settings")
        .gunner_id;
    let event_position = session.player.position();
    let actions = session
        .dispatch_ai_event(index, AiScriptEventType::Combat, event_position)
        .expect("dispatch combat");

    assert!(actions.iter().any(|action| {
        matches!(action, AiAction::Activate { task_id, .. } if *task_id == gunner_id)
    }));

    let target = *session
        .ai_task_targets
        .get(&gunner_id)
        .expect("loaded gunner target");

    assert_eq!(target.kind, AiTaskKind::StationaryGun);
    assert_eq!(session.ai[index].activation_task_id, Some(gunner_id));

    session.ai[index].position = target.position;
    session.ai[index].destination = None;
    session
        .advance_ai_activation(index)
        .expect("activate gunner");

    assert_eq!(session.ai[index].gunner_task_id, Some(gunner_id));
    assert_eq!(
        session
            .ai_script_settings(index)
            .expect("gunner settings")
            .gunner_status,
        1
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level3_alarm_switch_activation_presses_loaded_switch() {
    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission = MissionPath::parse("location0/level3").expect("mission path");
    let mut session =
        GameplaySession::load(&root, &mission, WorldVector::ZERO, 0.0).expect("level3 session");
    let index = (0..session.ai.len())
        .find(|index| {
            session
                .ai_script_settings(*index)
                .is_some_and(|settings| settings.alarm_trigger_id >= 0)
        })
        .expect("alarm-trigger agent");
    let switch_id = session
        .ai_script_settings(index)
        .expect("alarm settings")
        .alarm_trigger_id;
    let event_position = session.player.position();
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
        .ai_task_targets
        .get(&task_id)
        .expect("loaded switch target");

    assert_eq!(target.kind, AiTaskKind::Switch);
    session.ai[index].position = target.position;
    session.ai[index].destination = None;
    session
        .advance_ai_activation(index)
        .expect("activate switch");

    assert_eq!(
        session.flow.symbol("Switch_1200.isPressed"),
        Some(Scalar::Bool { value: true })
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level6_ai_targets_include_fire_task_positions() {
    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission = MissionPath::parse("location0/level6").expect("mission path");
    let session =
        GameplaySession::load(&root, &mission, WorldVector::ZERO, 0.0).expect("level6 session");
    let target = session.ai_task_targets.get(&204).expect("target task 204");
    let gun = session
        .ai_task_targets
        .get(&200)
        .expect("stationary gun task 200");

    assert_eq!(target.kind, AiTaskKind::Target);
    assert_eq!(gun.kind, AiTaskKind::StationaryGun);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_level1_area_activations_count_loaded_occupants() {
    use crate::coords::{mission_origin_engine, raw_to_local};
    use igix_qvm::Value;

    let root = DataRoot::open(corpus_root()).expect("corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let mut session = GameplaySession::load(&root, &mission_path, WorldVector::ZERO, 0.0)
        .expect("level1 session");

    session
        .step(
            &crate::player::PlayerInput::default(),
            &[],
            &crate::player::CollisionWorld::default(),
        )
        .expect("step");
    assert_eq!(
        session.flow.symbol("AreaActivate_306.nActive"),
        Some(Scalar::Int { value: 2 })
    );

    let area = session
        .mission
        .raw_tasks
        .iter()
        .find(|task| {
            task.task_id == 200
                && matches!(&task.arguments[1], Value::String { text } if text == "AreaActivate")
        })
        .expect("AreaActivate_200");
    let value = |index: usize| match &area.arguments[index] {
        Value::Int { value } => f64::from(*value),
        Value::Float { value } => f64::from(*value),
        _ => 0.0,
    };
    let origin = mission_origin_engine(&session.mission);
    let center = raw_to_local(raw_position(value(3), value(4), value(5)), origin);
    let agent = session
        .ai
        .iter_mut()
        .find(|agent| agent.state != crate::systems::AiAgentState::Dead)
        .expect("live agent");

    agent.position = center;
    agent.team = 0;
    session.publish_area_occupants();
    session.flow.step().expect("area step");

    assert_eq!(
        session.flow.symbol("AreaActivate_200.nActive"),
        Some(Scalar::Int { value: 1 })
    );
}
