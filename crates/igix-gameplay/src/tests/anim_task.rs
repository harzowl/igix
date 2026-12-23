//! `AnimTask` AnimData stream decoding, target binding and cutoff tests.

use igix_task::Scalar;

use crate::flow::{AnimTaskDrive, MissionFlowRuntime};
use crate::mission::{GameplayFieldValue, GameplayTaskRecord, MissionGameplayData};
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression, gameplay_field,
    gameplay_int as int_field, gameplay_record as record,
};
use crate::tests::object_support::{mission_data, runtime_from};
use crate::value::DataValue;

/// Builds one projected AnimTask record carrying a synthetic AnimData stream.
fn anim_task_record(
    raw_index: usize,
    task_id: i32,
    target_id: i32,
    keyframes: &[(i32, f32)],
) -> GameplayTaskRecord {
    let mut task = record(
        task_id,
        "AnimTask",
        vec![
            expression("Run", "external.run"),
            bool_field("Initial run", false),
            int_field("TargetID", target_id),
            gameplay_field(
                "AnimData",
                "AnimData",
                GameplayFieldValue::Raw {
                    value: DataValue::Int {
                        value: keyframes.len() as i32,
                    },
                },
            ),
        ],
    );
    task.header.raw_task_index = raw_index;
    task.trailing = keyframes
        .iter()
        .flat_map(|&(code, value)| [DataValue::Int { value: code }, DataValue::Float { value }])
        .collect();

    task
}

/// Builds one target task record with a stable raw mission task index.
fn target_record(raw_index: usize, task_id: i32, type_name: &str) -> GameplayTaskRecord {
    let fields = if matches!(type_name, "Car" | "Heli" | "Plane") {
        vec![expression("Play sound", "1")]
    } else {
        Vec::new()
    };
    let mut task = record(task_id, type_name, fields);
    task.header.raw_task_index = raw_index;

    task
}

/// Builds a runtime with one synthetic target and animated parameter stream.
fn runtime() -> MissionFlowRuntime {
    let mut runtime = runtime_from(vec![
        target_record(0, 10, "Car"),
        anim_task_record(1, 1, 10, &[(0x20, 2.0), (1, 0.5), (2, 0.25)]),
    ]);

    runtime.set_symbol("external.run", Scalar::Bool { value: false });

    runtime
}

/// Advances a runtime through its initial running delay tick.
fn running_after_delay() -> MissionFlowRuntime {
    let mut runtime = runtime();

    runtime.set_symbol("external.run", Scalar::Bool { value: true });
    runtime.step().expect("delay tick");

    runtime
}

/// Returns the single published AnimTask drive snapshot.
fn drive(runtime: &MissionFlowRuntime) -> AnimTaskDrive {
    runtime
        .anim_task_drives()
        .into_iter()
        .next()
        .expect("drive")
}

#[test]
fn anim_task_stream_waits_for_delay_and_publishes_target_parameters() {
    let runtime = runtime();
    let initial = drive(&runtime);

    assert_eq!(initial.target_task_id, 10);
    assert_eq!(initial.target_raw_task_index, Some(0));
    assert!(!initial.running);
    assert_eq!(initial.parameters.len(), 32);
    assert_eq!(initial.parameters[1], -1.0);
    assert_eq!(initial.parameters[2], -2.0);

    let mut runtime = running_after_delay();
    let waiting = drive(&runtime);

    assert!(waiting.running);
    assert_eq!(waiting.dispatch_count, 0);
    assert_eq!(waiting.parameters[1], -1.0);
    assert_eq!(waiting.parameters[2], -2.0);
    assert_eq!(waiting.tick, 1);

    runtime.step().expect("release tick");

    let released = drive(&runtime);

    assert_eq!(released.dispatch_count, 1);
    assert_eq!(released.parameters[1], 0.5);
    assert_eq!(released.parameters[2], 0.25);
    assert_eq!(released.tick, 2);
}

#[test]
fn anim_task_restart_preserves_target_binding_and_reset_parameters() {
    let mut runtime = running_after_delay();
    runtime.step().expect("release tick");
    assert_eq!(drive(&runtime).parameters[1], 0.5);
    runtime.restart();

    let restarted = drive(&runtime);

    assert_eq!(restarted.target_task_id, 10);
    assert_eq!(restarted.target_raw_task_index, Some(0));
    assert!(!restarted.running);
    assert_eq!(restarted.dispatch_count, 0);
    assert_eq!(restarted.tick, 0);
    assert_eq!(restarted.parameters[1], -1.0);
    assert_eq!(restarted.parameters[2], -2.0);

    runtime.set_symbol("external.run", Scalar::Bool { value: true });
    runtime.step().expect("restart delay tick");
    runtime.step().expect("restart release tick");

    let resumed = drive(&runtime);

    assert_eq!(resumed.dispatch_count, 1);
    assert_eq!(resumed.parameters[1], 0.5);
    assert_eq!(resumed.parameters[2], 0.25);
}

#[test]
fn anim_task_script_write_applies_heli_reset_sentinels() {
    let mut runtime = runtime_from(vec![
        target_record(0, 10, "Heli"),
        anim_task_record(1, 1, 10, &[(0x20, 2.0), (3, 0.5)]),
    ]);
    runtime.set_symbol("external.run", Scalar::Bool { value: false });

    let initial = drive(&runtime);

    assert_eq!(initial.parameters[0], 0.0);
    assert_eq!(initial.parameters[3], -1.0);
    assert_eq!(initial.parameters[4], -2.0);
    runtime.set_symbol("external.run", Scalar::Bool { value: true });
    runtime.step().expect("reset dispatch tick");

    let reset = drive(&runtime);

    assert_eq!(reset.dispatch_count, 0);
    assert_eq!(reset.parameters[3], -1.0);
    assert_eq!(reset.parameters[4], -2.0);
    runtime.step().expect("physics dispatch tick");

    let physics = drive(&runtime);

    assert_eq!(physics.dispatch_count, 1);
    assert_eq!(physics.parameters[3], 0.5);
}

#[test]
fn anim_task_accumulates_sub_tick_frame_deltas() {
    let mut at_30hz = runtime();
    at_30hz.set_symbol("external.run", Scalar::Bool { value: true });

    for _ in 0..10 {
        at_30hz.step().expect("30 Hz step");
    }

    let expected = drive(&at_30hz);

    for (frames, delta) in [(20_usize, 1.0_f64 / 60.0), (48, 1.0 / 144.0)] {
        let mut at_frame_rate = runtime();
        at_frame_rate.set_symbol("external.run", Scalar::Bool { value: true });

        for _ in 0..frames {
            at_frame_rate.advance(delta).expect("frame step");
        }

        let actual = drive(&at_frame_rate);

        assert_eq!(actual.tick, expected.tick);
        assert_eq!(actual.parameters, expected.parameters);
    }
}

#[test]
fn anim_task_holds_parameters_when_run_condition_stops() {
    let mut runtime = running_after_delay();

    runtime.step().expect("release tick");
    runtime.set_symbol("external.run", Scalar::Bool { value: false });
    runtime.step().expect("stopped tick");

    let stopped = drive(&runtime);

    assert!(!stopped.running);
    assert_eq!(stopped.parameters[1], 0.5);
    assert_eq!(stopped.tick, 2);
}

#[test]
fn anim_task_rejects_truncated_anim_data() {
    let data = mission_data();

    let mut task = anim_task_record(1, 1, 10, &[]);
    task.fields.retain(|field| field.name != "AnimData");
    task.fields.push(gameplay_field(
        "AnimData",
        "AnimData",
        GameplayFieldValue::Raw {
            value: DataValue::Int { value: 2 },
        },
    ));
    task.trailing = vec![DataValue::Int { value: 1 }];

    let projected = MissionGameplayData {
        tasks: vec![target_record(0, 10, "Car"), task],
    };
    let error = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect_err("truncated stream must fail closed");

    assert!(error.reason().contains("AnimData"), "{}", error.reason());
}
