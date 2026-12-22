//! Object model-variant selection tests.

use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::GameplayTaskRecord;
use crate::tests::gameplay_fields as fields;
use crate::tests::object_defaults::scamera_task_fields;
use crate::tests::object_support::{runtime_from, selected_model as model_for};

/// Builds one full state-bearing switch record.
fn switch_task(
    task_id: i32,
    on: &str,
    pressed_on: &str,
    off: &str,
    pressed_off: &str,
    broken: &str,
) -> GameplayTaskRecord {
    fields::gameplay_record(
        task_id,
        "Switch",
        vec![
            fields::gameplay_expression("On", "external.switch_on"),
            fields::gameplay_bool("Initial on", false),
            fields::gameplay_text("On model", on),
            fields::gameplay_text("On pressed model", pressed_on),
            fields::gameplay_text("Off model", off),
            fields::gameplay_text("Off pressed model", pressed_off),
            fields::gameplay_text("Destroyed model", broken),
            fields::gameplay_bool("Destructable", true),
        ],
    )
}

/// Builds one full terminal or explode-object record.
fn paired_task(task_id: i32, type_name: &str, intact: &str, broken: &str) -> GameplayTaskRecord {
    let mut fields = vec![
        fields::gameplay_expression("On Expression", "external.terminal_on"),
        fields::gameplay_expression("Explosion expression", "external.boom"),
    ];

    fields.extend(fields::gameplay_explosion_fields(0.0));
    fields.extend([
        fields::gameplay_text("Model", intact),
        fields::gameplay_text("Destroyed model", broken),
    ]);

    fields::gameplay_record(task_id, type_name, fields)
}

fn selection_tasks() -> Vec<GameplayTaskRecord> {
    vec![
        switch_task(
            31,
            "S_ON",
            "S_ON_PRESSED",
            "S_OFF",
            "S_OFF_PRESSED",
            "S_BROKEN",
        ),
        paired_task(32, "Terminal", "T_INTACT", "T_BROKEN"),
        paired_task(33, "ExplodeObject", "E_INTACT", "E_BROKEN"),
    ]
}

fn assert_selection(runtime: &MissionFlowRuntime, switch: &str, terminal: &str, explode: &str) {
    assert_eq!(model_for(runtime, 31).as_deref(), Some(switch));
    assert_eq!(model_for(runtime, 32).as_deref(), Some(terminal));
    assert_eq!(model_for(runtime, 33).as_deref(), Some(explode));
}

#[test]
fn switch_selection_falls_back_to_available_state_model() {
    let tasks = vec![switch_task(41, "FALLBACK_ON", "", "", "", "")];
    let runtime = runtime_from(tasks);

    assert_eq!(model_for(&runtime, 41).as_deref(), Some("FALLBACK_ON"));
}

#[test]
fn object_model_selection_tracks_switch_terminal_and_explosion_state() {
    let mut runtime = runtime_from(selection_tasks());

    assert_selection(&runtime, "S_OFF", "T_INTACT", "E_INTACT");

    runtime.set_symbol("external.switch_on", Scalar::Bool { value: true });
    runtime.step().expect("switch on");
    assert_eq!(model_for(&runtime, 31).as_deref(), Some("S_ON"));

    runtime.apply_interaction(31, "use").expect("switch press");
    assert_eq!(model_for(&runtime, 31).as_deref(), Some("S_ON_PRESSED"));

    runtime
        .set_task_flag("Switch", 31, "isDestroyed", true)
        .expect("switch destroyed");
    assert_eq!(model_for(&runtime, 31).as_deref(), Some("S_BROKEN"));

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.set_symbol("external.boom2", Scalar::Bool { value: true });
    runtime.step().expect("explosion");
    assert_eq!(model_for(&runtime, 32).as_deref(), Some("T_BROKEN"));
    assert_eq!(model_for(&runtime, 33).as_deref(), Some("E_BROKEN"));

    runtime.restart();
    assert_selection(&runtime, "S_OFF", "T_INTACT", "E_INTACT");
}

#[test]
fn non_destructible_switch_ignores_destroyed_event() {
    let task_fields = vec![
        fields::gameplay_expression("On", "external.switch_on"),
        fields::gameplay_bool("Initial on", false),
        fields::gameplay_text("On model", "ON"),
        fields::gameplay_text("On pressed model", ""),
        fields::gameplay_text("Off model", "OFF"),
        fields::gameplay_text("Off pressed model", ""),
        fields::gameplay_text("Destroyed model", "BROKEN"),
        fields::gameplay_bool("Destructable", false),
    ];
    let task = fields::gameplay_record(42, "Switch", task_fields);
    let mut runtime = runtime_from(vec![task]);

    runtime
        .set_task_flag("Switch", 42, "isDestroyed", true)
        .expect("ignored destroy event");

    assert!(matches!(
        runtime.symbol("Switch_42.isDestroyed"),
        Some(Scalar::Bool { value: false })
    ));
    assert_eq!(model_for(&runtime, 42).as_deref(), Some("OFF"));
}

#[test]
fn scamera_selection_swaps_destroyed_camera_model() {
    let mut camera_fields: Vec<_> = scamera_task_fields()
        .into_iter()
        .filter(|field| field.name != "Camera Model" && field.name != "Camera Destroyed Model")
        .collect();

    camera_fields.extend([
        fields::gameplay_text("Camera Model", "CAM"),
        fields::gameplay_text("Camera Destroyed Model", "CAM_BROKEN"),
        fields::gameplay_expression("On Expression", "1"),
    ]);

    let mut runtime = runtime_from(vec![fields::gameplay_record(54, "SCamera", camera_fields)]);

    assert_eq!(model_for(&runtime, 54).as_deref(), Some("CAM"));

    runtime
        .set_task_flag("SCamera", 54, "isExploded", true)
        .expect("destroy camera");

    assert_eq!(model_for(&runtime, 54).as_deref(), Some("CAM_BROKEN"));
}
