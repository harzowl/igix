//! Typed mission gameplay projection tests.

use igix_mission::{MissionData, MissionManifest};
use igix_qvm::RecordedCall;

use crate::GameplayErrorKind;
use crate::mission::{GameplayFieldValue, GameplayTaskFamily, MissionGameplayData};
use crate::tests::fixtures::{
    FixtureArg, declaration_args, float, int, manifest_args, recorded, symbol, task_new_args, text,
};

fn call(name: &str, args: &[FixtureArg]) -> RecordedCall {
    recorded(name, args)
}

fn declare(type_name: &str, fields: &[(&str, &str)]) -> RecordedCall {
    call(
        "Task_DeclareParameters",
        &declaration_args(type_name, fields),
    )
}

fn mission_with(calls: &[RecordedCall]) -> MissionData {
    MissionData::extract(calls).expect("extract mission")
}

fn trigger_declarations() -> Vec<RecordedCall> {
    vec![
        declare(
            "AreaActivate",
            &[
                ("Position", "ObjectPos"),
                ("Radius", "Real32"),
                ("Expression", "VarString"),
            ],
        ),
        declare(
            "GunPickup",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("ID", "EnumString32"),
            ],
        ),
        declare(
            "Explosion",
            &[("Position", "ObjectPos"), ("Count", "Int32")],
        ),
        declare(
            "PatrolPathCommand",
            &[("Command", "Int32"), ("Command Parameter", "Int32")],
        ),
        declare("HumanAI", &[("AI Type", "String32"), ("Graph ID", "Int32")]),
    ]
}

fn object_declarations() -> Vec<RecordedCall> {
    vec![
        declare("Vehicle", &[("Model", "String16")]),
        declare(
            "StationaryGun",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Holder model", "String16"),
                ("Weapon ID", "String32"),
                ("Max up angle", "Degrees"),
                ("Max down angle", "Degrees"),
                ("Max sideways angle", "Degrees"),
                ("Ammo", "Int32"),
            ],
        ),
        declare("AnimTask", &[("Clip", "Int32"), ("Enabled", "bool8")]),
        declare(
            "ConditionalSound",
            &[("Condition", "VarString"), ("Definition", "String16")],
        ),
        declare(
            "Building",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Model", "String16"),
            ],
        ),
    ]
}

fn trigger_task_calls() -> Vec<RecordedCall> {
    let mut calls = trigger_action_task_calls();

    calls.extend(patrol_ai_task_calls());

    calls
}

/// Builds area-trigger, pickup and explosion task records for projection fixtures.
fn trigger_action_task_calls() -> Vec<RecordedCall> {
    vec![
        call(
            "Task_New",
            &task_new_args(
                1,
                "AreaActivate",
                &[
                    int(1),
                    int(2),
                    int(3),
                    float(5.0),
                    text("AreaActivate_1.nActive > 0"),
                ],
            ),
        ),
        call(
            "Task_New",
            &task_new_args(
                2,
                "GunPickup",
                &[
                    float(4.0),
                    float(5.0),
                    float(6.0),
                    float(0.0),
                    float(0.0),
                    float(0.5),
                    text("WEAPON_ID_GLOCK"),
                ],
            ),
        ),
        call(
            "Task_New",
            &task_new_args(
                3,
                "Explosion",
                &[float(1.0), float(2.0), float(3.0), int(8)],
            ),
        ),
    ]
}

/// Builds patrol-path and HumanAI task records for projection fixtures.
fn patrol_ai_task_calls() -> Vec<RecordedCall> {
    vec![
        call("Task_New", &task_new_args(4, "PatrolPath", &[])),
        call(
            "Task_New",
            &task_new_args(5, "PatrolPathCommand", &[int(0), int(41)]),
        ),
        call(
            "Task_New",
            &task_new_args(6, "HumanAI", &[text("AITYPE_PATROL_AK"), int(12)]),
        ),
    ]
}

fn object_task_calls() -> Vec<RecordedCall> {
    let mut calls = vehicle_and_gun_task_calls();

    calls.extend(animated_object_task_calls());

    calls
}

/// Builds vehicle and stationary-gun task records for projection fixtures.
fn vehicle_and_gun_task_calls() -> Vec<RecordedCall> {
    vec![
        call(
            "Task_New",
            &task_new_args(7, "Vehicle", &[text("car_model")]),
        ),
        call(
            "Task_New",
            &task_new_args(
                8,
                "StationaryGun",
                &[
                    float(1.0),
                    float(2.0),
                    float(3.0),
                    float(0.0),
                    float(0.0),
                    float(0.0),
                    text("holder"),
                    text("WEAPON_ID_M2HB"),
                    float(45.0),
                    float(30.0),
                    float(180.0),
                    int(10000),
                ],
            ),
        ),
    ]
}

/// Builds animation, conditional-sound and building task records.
fn animated_object_task_calls() -> Vec<RecordedCall> {
    vec![
        call(
            "Task_New",
            &task_new_args(9, "AnimTask", &[int(12), symbol("TRUE")]),
        ),
        call(
            "Task_New",
            &task_new_args(
                10,
                "ConditionalSound",
                &[text("AlarmControl_1.isAlarm"), text("alarmsystem_working")],
            ),
        ),
        call(
            "Task_New",
            &task_new_args(
                11,
                "Building",
                &[
                    float(10.0),
                    float(20.0),
                    float(30.0),
                    float(0.0),
                    float(0.0),
                    float(0.0),
                    text("building_model"),
                ],
            ),
        ),
    ]
}

fn sample_calls() -> Vec<RecordedCall> {
    let mut calls = vec![call("DefineMission", &manifest_args())];

    calls.extend(trigger_declarations());
    calls.extend(object_declarations());
    calls.extend(trigger_task_calls());
    calls.extend(object_task_calls());

    calls
}

fn assert_family_counts(projected: &MissionGameplayData) {
    let expected = [
        (GameplayTaskFamily::Trigger, 1),
        (GameplayTaskFamily::Pickup, 1),
        (GameplayTaskFamily::Effect, 1),
        (GameplayTaskFamily::Patrol, 2),
        (GameplayTaskFamily::Ai, 1),
        (GameplayTaskFamily::Vehicle, 1),
        (GameplayTaskFamily::StationaryGun, 1),
        (GameplayTaskFamily::Animation, 1),
        (GameplayTaskFamily::Audio, 1),
        (GameplayTaskFamily::Object, 1),
    ];

    for (family, count) in expected {
        assert_eq!(projected.tasks_in(family).count(), count, "{family:?}");
    }
}

/// Projects one mission and asserts every raw task produced a gameplay task.
fn project_all_tasks(data: &igix_mission::MissionData) -> MissionGameplayData {
    let projected = MissionGameplayData::project(data).expect("project gameplay");

    assert_eq!(projected.tasks.len(), data.world_state.raw_tasks.len());

    projected
}

#[test]
fn mission_projection_preserves_typed_fields_and_classifies_families() {
    let data = mission_with(&sample_calls());
    let projected = project_all_tasks(&data);
    assert_family_counts(&projected);

    let trigger = projected.tasks[0].field("Expression").expect("expression");

    assert_eq!(
        trigger.value,
        GameplayFieldValue::Expression {
            source: "AreaActivate_1.nActive > 0".to_owned()
        }
    );

    let pickup = projected.tasks[1].field("ID").expect("pickup id");

    assert_eq!(
        pickup.value,
        GameplayFieldValue::Text {
            value: "WEAPON_ID_GLOCK".to_owned()
        }
    );

    let smoke = projected.tasks[2].field("Position").expect("position");

    assert!(matches!(smoke.value, GameplayFieldValue::Position { .. }));
}

#[test]
fn malformed_declared_tasks_fail_closed() {
    let mut calls = vec![
        call("DefineMission", &manifest_args()),
        declare(
            "Explosion",
            &[("Position", "ObjectPos"), ("Count", "Int32")],
        ),
        call(
            "Task_New",
            &task_new_args(1, "Explosion", &[float(1.0), float(2.0), float(3.0)]),
        ),
    ];
    let data = mission_with(&calls);
    let error = MissionGameplayData::project(&data).expect_err("missing count");

    assert_eq!(error.kind(), GameplayErrorKind::MalformedCallback);

    calls.pop();
    calls.push(call(
        "Task_New",
        &task_new_args(
            1,
            "Explosion",
            &[float(1.0), float(2.0), float(3.0), text("bad-count")],
        ),
    ));

    let data = mission_with(&calls);
    let error = MissionGameplayData::project(&data).expect_err("bad count type");

    assert_eq!(error.kind(), GameplayErrorKind::InvalidValue);

    let _ = MissionManifest::extract(&calls);
}

#[test]
fn projection_uses_owner_family_metadata_and_keeps_unknown_explicit() {
    let calls = vec![
        call("DefineMission", &manifest_args()),
        call("Task_New", &task_new_args(1, "MysteryTask", &[])),
        call("Task_New", &task_new_args(2, "LevelFlow", &[])),
        call(
            "Task_New",
            &task_new_args(
                3,
                "HumanPlayer",
                &[
                    float(0.0),
                    float(0.0),
                    float(0.0),
                    float(0.0),
                    text("000_01_1"),
                    int(0),
                ],
            ),
        ),
    ];
    let data = mission_with(&calls);
    let projected = MissionGameplayData::project(&data).expect("project gameplay");

    assert_eq!(projected.tasks[0].family, GameplayTaskFamily::Unknown);
    assert_eq!(projected.tasks[1].family, GameplayTaskFamily::MissionFlow);
    assert_eq!(projected.tasks[2].family, GameplayTaskFamily::Player);
    assert_eq!(data.summary_state.unknown_task_types, ["MysteryTask"]);
}
