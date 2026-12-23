//! `ConditionalSound` loading, condition latches and playback requests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::MissionGameplayData;
use crate::tests::fixtures::{float, manifest_args, nested, recorded, symbol, task_new_args, text};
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

/// Builds one ConditionalSound child inside a gating ConditionalContainer.
fn container_sound_runtime(one_shot: bool) -> MissionFlowRuntime {
    let mut calls = sound_calls("external.trigger", one_shot, None);

    calls.push(flow_declaration(
        "ConditionalContainer",
        &[
            ("Condition", "VarString"),
            ("Run at start", "VarString"),
            ("Run at stop", "VarString"),
        ],
    ));
    calls.push(recorded(
        "Task_New",
        &task_new_args(
            200,
            "ConditionalContainer",
            &[
                text("external.cutscene"),
                text(""),
                text(""),
                nested(Vec::new()),
            ],
        ),
    ));

    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.trigger", Scalar::Bool { value: false });
    runtime.set_symbol("external.cutscene", Scalar::Bool { value: true });

    runtime
}

#[test]
fn conditional_sound_stops_when_parent_container_stops() {
    for one_shot in [false, true] {
        let mut runtime = container_sound_runtime(one_shot);

        runtime.set_symbol("external.trigger", Scalar::Bool { value: true });
        runtime.step().expect("container tick");
        runtime.step().expect("sound start tick");
        assert!(runtime.conditional_sound_drives()[0].playback.playing);

        runtime.set_symbol("external.cutscene", Scalar::Bool { value: false });
        runtime.step().expect("container stop tick");
        runtime.step().expect("sound stop tick");

        let stopped = runtime.conditional_sound_drives().remove(0);

        assert!(!stopped.running, "one_shot={one_shot}");
        assert!(!stopped.playback.playing, "one_shot={one_shot}");
        assert!(stopped.playback.started, "one_shot={one_shot}");
    }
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

/// Builds one graph-backed playback spec for envelope tests.
fn graph_playback_spec() -> crate::definitions::SoundPlaybackSpec {
    crate::definitions::SoundPlaybackSpec {
        base: crate::definitions::SoundBase {
            sample_key: "TEST".to_owned(),
            volume: 0.5,
            min_distance: 0.0,
            max_distance: 10.0,
            offset: crate::definitions::SoundOffset {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        },
        offset_is_group_local: false,
        looping: true,
        duration_seconds: None,
        graph: Some(crate::definitions::SoundGraphSpec {
            gain_param: 0,
            pitch_param: 1,
            key_param: 2,
            pitch_add_param: 3,
            gain_curve: vec![0.0, 0.5, 1.0],
            pitch_curve: vec![0.5, 1.0, 1.5],
        }),
        trigger: None,
        volume_param: -1,
        pitch_param: -1,
        key_param: -1,
    }
}

#[test]
fn sound_graph_and_trigger_envelopes_are_consumed() {
    let spec = graph_playback_spec();
    let graph = spec.graph.as_ref().expect("graph");

    assert!((graph.gain_at(0.5) - 0.5).abs() < 1.0e-6);
    assert!((graph.pitch_at(1.0) - 1.5).abs() < 1.0e-6);
    assert!((spec.volume_at(0.5) - 0.25).abs() < 1.0e-6);
    assert!((spec.pitch_at(0.0) - 0.5).abs() < 1.0e-6);

    let trigger = crate::definitions::SoundTriggerSpec {
        trigger_param: 0,
        gain_param: 1,
        pitch_param: 2,
        key_param: 3,
        invert: false,
    };
    assert!(!trigger.fires(0.0));
    assert!(trigger.fires(1.0));

    let inverted = crate::definitions::SoundTriggerSpec {
        invert: true,
        ..trigger
    };
    assert!(inverted.fires(0.0));
    assert!(!inverted.fires(1.0));

    let simple = crate::definitions::SoundPlaybackSpec::simple_stream("_CUT01_01".to_owned());
    assert_eq!(simple.base.sample_key, "_CUT01_01");
    assert!(!simple.looping);
}

#[test]
fn sound_parameters_drive_graph_envelopes_keys_and_triggers() {
    let spec = graph_playback_spec();
    let mut parameters = crate::sound::SoundPlaybackParameters::default();
    parameters.set_float(0, 0.5);
    parameters.set_float(1, 1.0);
    parameters.set_float(2, 0.0);
    parameters.set_float(3, 0.25);
    parameters.set_key(2, "CUSTOM_KEY".to_owned());

    assert!((spec.volume_with_parameters(&parameters) - 0.25).abs() < 1.0e-6);
    assert!((spec.pitch_with_parameters(&parameters) - 1.75).abs() < 1.0e-6);
    assert_eq!(spec.sample_key_with_parameters(&parameters), "CUSTOM_KEY");
    assert!(spec.triggered_by(&parameters));

    let trigger = crate::definitions::SoundPlaybackSpec {
        base: spec.base.clone(),
        offset_is_group_local: false,
        looping: false,
        duration_seconds: Some(1.0),
        graph: None,
        trigger: Some(crate::definitions::SoundTriggerSpec {
            trigger_param: 4,
            gain_param: 5,
            pitch_param: 6,
            key_param: 7,
            invert: false,
        }),
        volume_param: -1,
        pitch_param: -1,
        key_param: -1,
    };
    parameters.set_float(4, 0.0);
    assert!(!trigger.triggered_by(&parameters));
    parameters.set_float(4, 1.0);
    parameters.set_float(5, 0.5);
    parameters.set_float(6, 1.5);
    parameters.set_key(7, "TRIGGER_KEY".to_owned());
    assert!(trigger.triggered_by(&parameters));
    assert!((trigger.volume_with_parameters(&parameters) - 0.25).abs() < 1.0e-6);
    assert!((trigger.pitch_with_parameters(&parameters) - 1.5).abs() < 1.0e-6);
    assert_eq!(
        trigger.sample_key_with_parameters(&parameters),
        "TRIGGER_KEY"
    );
}
