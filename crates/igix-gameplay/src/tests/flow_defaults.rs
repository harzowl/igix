//! Fail-closed validation for required script-declared flow fields.

use igix_qvm::RecordedCall;

use crate::flow::MissionFlowRuntime;
use crate::mission::{GameplayTaskRecord, MissionGameplayData};
use crate::tests::fixtures::{manifest_args, recorded, symbol, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record, runtime_from_data};
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression, gameplay_record as record,
    gameplay_text as text_field,
};

/// Projects and loads one synthetic mission flow, returning the structured failure.
fn load_error(calls: &[RecordedCall]) -> crate::GameplayError {
    let data = igix_mission::MissionData::extract(calls).expect("mission data");

    runtime_from_data(&data).expect_err("runtime should fail closed")
}

/// Builds one minimal `StatusMessage` task missing its presentation fields.
fn status_calls() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("StatusMessage", &[("Send", "VarString")]),
        flow_task_record(1, "StatusMessage", "StatusMessage_1", &[text("TRUE")]),
    ]
}

/// Builds one minimal `CutScene` task with selected setup fields present.
fn cutscene_calls(include_initial_run: bool, include_time_scale: bool) -> Vec<RecordedCall> {
    let mut fields = vec![
        ("Run", "VarString"),
        ("Reset", "VarString"),
        ("Time delta (seconds)", "VarString"),
        ("Start time (seconds)", "Real32"),
    ];
    let mut values = vec![
        text("TRUE"),
        text("FALSE"),
        text(""),
        crate::tests::fixtures::float(0.0),
    ];

    if include_initial_run {
        fields.push(("Initial run", "bool8"));
        values.push(symbol("TRUE"));
    }

    if include_time_scale {
        fields.push(("Time scale", "Real32"));
        values.push(crate::tests::fixtures::float(1.0));
    }

    fields.extend([
        ("Viewport height factor", "Real32"),
        ("Viewport height factor fade in time", "Real32"),
        ("Viewport height factor fade out time", "Real32"),
        ("Time of day", "Real32"),
    ]);
    values.extend([
        crate::tests::fixtures::float(0.7),
        crate::tests::fixtures::float(0.0),
        crate::tests::fixtures::float(0.0),
        crate::tests::fixtures::float(0.0),
    ]);

    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("CutScene", &fields),
        flow_task_record(2, "CutScene", "CutScene_2", &values),
    ]
}

#[test]
fn flow_status_and_cutscene_fields_fail_closed_when_missing() {
    let error = load_error(&status_calls());

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Text"), "{}", error.reason());

    let error = load_error(&cutscene_calls(true, false));

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Time scale"), "{}", error.reason());

    let error = load_error(&cutscene_calls(false, true));

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Initial run"), "{}", error.reason());
}

/// Builds one projected task directly and returns its load failure.
fn task_error(task: GameplayTaskRecord) -> crate::GameplayError {
    let data = igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data");
    let projected = MissionGameplayData { tasks: vec![task] };

    MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect_err("runtime should fail closed")
}

#[test]
fn remaining_scalar_and_expression_fields_fail_closed_when_missing() {
    let error = task_error(record(3, "EditVariable", vec![expression("Add", "1")]));

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(
        error.reason().contains("Initial value"),
        "{}",
        error.reason()
    );

    let error = task_error(record(4, "Switch", vec![expression("On", "TRUE")]));

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Initial on"), "{}", error.reason());

    let error = task_error(record(
        5,
        "AnimTask",
        vec![bool_field("Initial run", false)],
    ));

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Run"), "{}", error.reason());

    let error = task_error(record(
        6,
        "ExplodeObject",
        vec![
            expression("Explosion expression", "TRUE"),
            text_field("Model", ""),
            text_field("Destroyed model", ""),
        ],
    ));

    // Missing explosion fields are rejected before any runtime mutation.

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);

    let reason = error.reason();

    assert!(reason.contains("Damage scale"), "{reason}");
}
