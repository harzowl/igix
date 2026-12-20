//! Fail-closed validation for required script-declared flow fields.

use igix_qvm::RecordedCall;

use crate::tests::fixtures::{manifest_args, recorded, symbol, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record, runtime_from_data};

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
    let mut fields = vec![("Run", "VarString"), ("Reset", "VarString")];
    let mut values = vec![text("TRUE"), text("FALSE")];

    if include_initial_run {
        fields.push(("Initial run", "bool8"));
        values.push(symbol("TRUE"));
    }

    if include_time_scale {
        fields.push(("Time scale", "Real32"));
        values.push(crate::tests::fixtures::float(1.0));
    }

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
