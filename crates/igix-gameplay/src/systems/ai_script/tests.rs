//! Synthetic AI script host, default-handler and action tests.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::MissionData;

use crate::player::WorldVector;
use crate::systems::ai_script::{AiAction, AiScriptEventType, AiScriptRuntime, AiScriptSettings};
use crate::tests::fixtures::{
    ScriptCall, build_script, declaration_args, float, int, manifest_args, nested, task_new_args,
    text, write_root,
};

/// Builds one flat-call QVM fixture from a callback name and arguments.
fn call(name: &'static str, args: Vec<crate::tests::fixtures::FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Builds a minimal mission fixture with one HumanAI task and script files.
fn mission_root(
    mission_script: Vec<u8>,
    common_script: Option<Vec<u8>>,
) -> (tempfile::TempDir, DataRoot) {
    let objects = build_script(&[
        call(
            "Task_DeclareParameters",
            declaration_args("HumanAI", &[("AI Type", "String32"), ("Graph ID", "Int32")]),
        ),
        call(
            "Task_New",
            task_new_args(42, "HumanAI", &[text("AITYPE_PATROL_AK"), int(11)]),
        ),
    ]);
    let mut files = vec![
        (
            "missions/location0/level1/mission.qvm",
            build_script(&[call("DefineMission", manifest_args())]),
        ),
        ("missions/location0/level1/objects.qvm", objects),
        (
            "missions/location0/level1/terrain/terrain.qvm",
            build_script(&[]),
        ),
        ("missions/location0/level1/ai/42.qvm", mission_script),
    ];

    if let Some(common) = common_script {
        files.push(("common/ai/patrol.qvm", common));
    }

    write_root(&files)
}

/// Builds one mission fixture and loads its AI script runtime.
fn runtime_fixture(
    mission_script: Vec<u8>,
    common_script: Option<Vec<u8>>,
) -> (tempfile::TempDir, AiScriptRuntime) {
    let (temp, root) = mission_root(mission_script, common_script);
    let path = MissionPath::parse("location0/level1").expect("mission path");
    let data = MissionData::builder()
        .root(&root)
        .mission(&path)
        .build()
        .expect("load mission");
    let runtime = AiScriptRuntime::builder()
        .root(&root)
        .mission_rel("location0/level1")
        .mission(&data)
        .build()
        .expect("load AI scripts");

    (temp, runtime)
}

/// Dispatches one event at the origin and returns the updated settings snapshot.
fn settings_after_event(
    runtime: &mut AiScriptRuntime,
    event_type: AiScriptEventType,
) -> AiScriptSettings {
    let origin = WorldVector::ZERO;

    runtime
        .dispatch_event(0, event_type, origin, origin, 0.0)
        .expect("dispatch script event");

    runtime.settings(0).expect("settings snapshot")
}

#[test]
fn ai_script_runs_mission_default_handler_and_reports_settings() {
    let common = build_script(&[
        call("AIAction_Idle", vec![int(9)]),
        call("AIFunction_SetViewLength", vec![float(12.5)]),
        call("AIFunction_SetAlarmControlID", vec![int(77)]),
    ]);
    let mission = build_script(&[call("AIFunction_DefaultHandler", Vec::new())]);
    let (_temp, mut runtime) = runtime_fixture(mission, Some(common));

    assert_eq!(runtime.mission_script_count(), 1);
    assert_eq!(runtime.common_script_count(), 1);
    assert_eq!(runtime.agent_count(), 1);
    assert_eq!(runtime.loaded_count(), 1);

    let origin = WorldVector::ZERO;
    let actions = runtime
        .dispatch_event(0, AiScriptEventType::Idle, origin, origin, 0.0)
        .expect("dispatch idle");

    assert_eq!(actions, vec![AiAction::Idle { extra: 9 }]);

    let settings = runtime.settings(0).expect("settings snapshot");

    assert_eq!(settings.alarm.alarm_control_id, 77);
    assert!((settings.view.view_length - 51_200.0).abs() < 1.0e-6);
}

#[test]
fn animation_interval_uses_loaded_seconds_and_schedules_animation_events() {
    let mission = build_script(&[
        call(
            "AIFunction_SetAnimationInterval",
            vec![float(1.0 / 30.0), float(1.0 / 30.0)],
        ),
        call("AIFunction_AddAnimationEntry", vec![int(77), float(1.0)]),
        call(
            "AIAction_PlayAnimation",
            vec![
                nested(vec![call("AIFunction_GetAnimationToPlay", Vec::new())]),
                int(0),
            ],
        ),
    ]);
    let (_temp, mut runtime) = runtime_fixture(mission, None);
    let origin = WorldVector::ZERO;
    let actions = runtime
        .dispatch_event(0, AiScriptEventType::Create, origin, origin, 0.0)
        .expect("dispatch create");

    assert_eq!(
        actions,
        vec![AiAction::PlayAnimation {
            clip_id: 77,
            extra: 0
        }]
    );
    assert_animation_interval_state(&runtime, 1, 1, 1);
    assert_eq!(
        runtime
            .settings(0)
            .expect("settings")
            .core
            .animation_clip_ids,
        vec![77]
    );
    assert!(!runtime.advance_animation_interval(0));
    assert_animation_interval_state(&runtime, 1, 1, 0);
    assert!(runtime.advance_animation_interval(0));
    assert_animation_interval_state(&runtime, 1, 1, 1);
}

fn assert_animation_interval_state(
    runtime: &AiScriptRuntime,
    minimum: i32,
    maximum: i32,
    remaining: i32,
) {
    let settings = runtime.settings(0).expect("settings snapshot");

    assert_eq!(settings.core.animation_interval_min_ticks, minimum);
    assert_eq!(settings.core.animation_interval_max_ticks, maximum);
    assert_eq!(settings.core.animation_interval_remaining_ticks, remaining);
}

#[test]
fn ai_script_event_updates_persistent_defense_and_death_settings() {
    let mission = build_script(&[
        call("AIFunction_SetInvulnerability", vec![int(1)]),
        call("AIFunction_SetInstantDeath", vec![int(0)]),
        call("AIFunction_SetDeathAnimation", vec![int(85)]),
    ]);
    let (_temp, mut runtime) = runtime_fixture(mission, None);
    let settings = settings_after_event(&mut runtime, AiScriptEventType::TakingDamage);

    assert_eq!(settings.core.invulnerability, 1);
    assert!(settings.core.instant_death);
    assert_eq!(settings.core.death_animation, 85);
}

#[test]
fn ai_script_alarm_control_query_tracks_host_status() {
    let mission = build_script(&[
        call("AIFunction_SetAlarmControlID", vec![int(77)]),
        call(
            "AIFunction_SetDeathAnimation",
            vec![nested(vec![call(
                "AIFunction_GetAlarmControlStatus",
                Vec::new(),
            )])],
        ),
    ]);
    let (_temp, mut runtime) = runtime_fixture(mission, None);
    let settings = settings_after_event(&mut runtime, AiScriptEventType::Create);

    assert_eq!(settings.core.death_animation, 0);

    runtime.set_alarm_control_status(77, true);

    let settings = settings_after_event(&mut runtime, AiScriptEventType::AlarmOn);

    assert_eq!(settings.core.death_animation, 1);
    assert_eq!(settings.alarm.alarm_control_status, 1);
}

/// Dispatches one script event from a synthetic mission and returns queued actions.
fn dispatch_position_action(
    mission: Vec<u8>,
    event_type: AiScriptEventType,
    event_position: WorldVector,
) -> Vec<AiAction> {
    let (_temp, mut runtime) = runtime_fixture(mission, None);
    let agent_position = WorldVector::ZERO;

    runtime
        .dispatch_event(0, event_type, event_position, agent_position, 0.0)
        .expect("dispatch event")
}

#[test]
fn ai_script_preserves_event_position_in_move_actions() {
    let mission = build_script(&[call("AIAction_MoveToEvent", vec![int(1), int(4)])]);
    let event_position = WorldVector::new(1.0, 2.0, 3.0);
    let actions = dispatch_position_action(mission, AiScriptEventType::Alert, event_position);

    assert_eq!(
        actions,
        vec![AiAction::MoveToEvent {
            run_mode: 1,
            extra: 4,
            event_position
        }]
    );
}

#[test]
fn ai_script_preserves_event_position_in_fall_flat_actions() {
    let mission = build_script(&[call("AIAction_FallFlat", vec![float(2.5), int(0)])]);
    let event_position = WorldVector::new(1.0, 2.0, 3.0);
    let actions = dispatch_position_action(mission, AiScriptEventType::GunshotMiss, event_position);

    assert_eq!(
        actions,
        vec![AiAction::FallFlat {
            duration_seconds: 2.5,
            extra: 0,
            event_position
        }]
    );
}

#[test]
fn common_ai_bank_discovers_scripts_and_maps_engine_ai_types() {
    let profile = build_script(&[call("AIFunction_DefaultHandler", Vec::new())]);
    let files = [
        ("common/ai/patrol.qvm", profile.clone()),
        ("common/ai/guard.qvm", profile),
        ("common/ai/custom.qvm", build_script(&[])),
        ("common/ai/settings.qvm", build_script(&[])),
    ];
    let (_temp, root) = write_root(&files);
    let bank = super::bank::AiScriptBank::load_common(&root).expect("load common scripts");

    assert_eq!(bank.common_count(), 3);
    assert!(bank.common_script("custom").is_some());
    assert!(bank.common_script("settings").is_none());
    assert_eq!(
        bank.common_profile_for_ai_type("AITYPE_PATROL_AK"),
        Some("patrol")
    );
    assert_eq!(
        bank.common_profile_for_ai_type("AITYPE_GUARD_AK"),
        Some("guard")
    );
    assert_eq!(bank.common_profile_for_ai_type("AITYPE_UNKNOWN"), None);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_retail_common_ai_scripts_resolve_native_calls() {
    use igix_assets::DataRoot;
    use igix_test_support::corpus_root;

    let root = DataRoot::open(corpus_root()).expect("open corpus root");

    super::verify_common_ai_scripts(&root).expect("resolve common AI profile calls");
}
