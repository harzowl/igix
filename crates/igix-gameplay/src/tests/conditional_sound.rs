//! `ConditionalSound` loading, condition latches and playback requests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::MissionGameplayData;
use crate::tests::fixtures::{float, manifest_args, recorded, symbol, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record, runtime_from_calls};
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression, gameplay_record as record,
    gameplay_text as text_field,
};
use crate::tests::object_support::mission_data;

/// Builds synthetic mission data with two conditional sound tasks.
fn sound_calls(condition: &str, one_shot: bool, missing: Option<&str>) -> Vec<RecordedCall> {
    let fields = [
        ("Condition", "VarString"),
        ("SoundDef", "String32"),
        ("Position", "ObjectPos"),
        ("Simple", "bool8"),
        ("OneShot", "bool8"),
        ("Relative to microphone", "bool8"),
    ];
    let mut calls = vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("ConditionalSound", &fields),
    ];
    let values = [
        text(condition),
        text("alarmsystem_working"),
        float(4096.0),
        float(0.0),
        float(0.0),
        symbol("FALSE"),
        symbol(if one_shot { "TRUE" } else { "FALSE" }),
        symbol("TRUE"),
    ];

    if missing.is_none() {
        calls.push(flow_task_record(
            96,
            "ConditionalSound",
            "ConditionalSound_96",
            &values,
        ));
    }

    calls
}

fn sound_runtime(one_shot: bool) -> MissionFlowRuntime {
    let calls = sound_calls("external.trigger", one_shot, None);
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.trigger", Scalar::Bool { value: false });

    runtime
}

#[test]
fn conditional_sound_tracks_condition_edges_and_generations() {
    let mut runtime = sound_runtime(false);

    assert_conditional_sound_initially_stopped(&mut runtime);
    start_conditional_sound(&mut runtime);
    assert_active_conditional_sound(&runtime);
    stop_conditional_sound(&mut runtime);
    restart_conditional_sound(&mut runtime);
}

/// Asserts the new conditional sound starts with stopped flag symbols.
fn assert_conditional_sound_initially_stopped(runtime: &mut MissionFlowRuntime) {
    runtime.step().expect("initial step");
    assert_eq!(
        runtime.symbol("ConditionalSound_96.isRun"),
        Some(Scalar::Bool { value: false })
    );
    assert_eq!(
        runtime.symbol("ConditionalSound_96.isPlaying"),
        Some(Scalar::Bool { value: false })
    );
}

/// Triggers the conditional sound and advances one step.
fn start_conditional_sound(runtime: &mut MissionFlowRuntime) {
    runtime.set_symbol("external.trigger", Scalar::Bool { value: true });
    runtime.step().expect("start step");
}

/// Asserts the active drive playback fields and last-run symbol.
fn assert_active_conditional_sound(runtime: &MissionFlowRuntime) {
    let drives = runtime.conditional_sound_drives();
    let active: Vec<_> = drives
        .into_iter()
        .filter(|drive| drive.running && drive.playback.started && drive.playback.playing)
        .collect();

    assert_eq!(active.len(), 1);

    let playback = &active[0].playback;

    assert_eq!(playback.sound_name, "alarmsystem_working");
    assert_eq!(playback.generation, 1);
    assert_eq!(active[0].position.x, 1.0);
    assert_eq!(
        runtime.symbol("ConditionalSound_96.isLastRun"),
        Some(Scalar::Bool { value: false })
    );
}

/// Clears the trigger and asserts playback stops without resetting generation.
fn stop_conditional_sound(runtime: &mut MissionFlowRuntime) {
    runtime.set_symbol("external.trigger", Scalar::Bool { value: false });
    runtime.step().expect("stop step");

    let stopped = runtime.conditional_sound_drives().remove(0);

    assert!(!stopped.running);
    assert!(stopped.playback.started);
    assert!(!stopped.playback.playing);
    assert_eq!(stopped.playback.generation, 1);
}

/// Re-triggers the sound and asserts playback starts at generation two.
fn restart_conditional_sound(runtime: &mut MissionFlowRuntime) {
    runtime.set_symbol("external.trigger", Scalar::Bool { value: true });
    runtime.step().expect("restart step");

    let restarted = runtime.conditional_sound_drives().remove(0);

    assert!(restarted.playback.playing);
    assert_eq!(restarted.playback.generation, 2);
}

#[test]
fn conditional_sound_one_shot_latches_after_first_start() {
    let mut runtime = sound_runtime(true);

    runtime.set_symbol("external.trigger", Scalar::Bool { value: true });
    runtime.step().expect("start step");
    runtime.set_symbol("external.trigger", Scalar::Bool { value: false });
    runtime.step().expect("latched step");

    let drive = runtime.conditional_sound_drives().remove(0);

    assert!(!drive.running);
    assert!(drive.playback.started);
    assert!(drive.playback.playing);
    assert_eq!(drive.playback.generation, 1);
}

#[test]
fn conditional_sound_requires_all_declared_fields() {
    let task = record(
        96,
        "ConditionalSound",
        vec![
            expression("Condition", "TRUE"),
            text_field("SoundDef", "alarmsystem_working"),
            bool_field("Simple", false),
            bool_field("OneShot", false),
            bool_field("Relative to microphone", true),
        ],
    );
    let data = mission_data();
    let projected = MissionGameplayData { tasks: vec![task] };
    let error = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect_err("missing sound fields must fail closed");

    assert!(error.reason().contains("Position"), "{}", error.reason());
}
