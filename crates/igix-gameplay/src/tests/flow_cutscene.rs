//! Script-driven cutscene timeline, camera playback, skipping and container gating tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::{MissionFlowRuntime, MissionFlowTransition};
use crate::tests::fixtures::{
    FixtureArg, float, int, manifest_args, recorded, symbol, task_new_args, text,
};
use crate::tests::flow_support::{flow_declaration, runtime_from_calls};

/// Builds one complete `EditCamera` task call with all declared fields.
fn edit_camera_task(
    task_id: i32,
    position: [f32; 3],
    duration: f32,
    smooth_to_next: bool,
) -> RecordedCall {
    let mut args = task_new_args(task_id, "EditCamera", &[]);

    args.extend([
        float(position[0]),
        float(position[1]),
        float(position[2]),
        float(-std::f32::consts::FRAC_PI_2),
        float(0.0),
        float(0.0),
        float(1.0),
        float(duration),
        int(-1),
        symbol("TRUE"),
        int(-1),
        symbol("TRUE"),
        symbol(if smooth_to_next { "TRUE" } else { "FALSE" }),
        float(-1.0),
        text("CAMERAFILTER_TYPE_NONE"),
        float(0.5),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
    ]);

    recorded("Task_New", &args)
}

/// Declares the complete `EditCamera` product field schema.
fn edit_camera_declaration() -> RecordedCall {
    flow_declaration(
        "EditCamera",
        &[
            ("Position", "ObjectPos"),
            ("Alpha", "Angle"),
            ("Beta", "Angle"),
            ("Gamma", "Angle"),
            ("FOV", "Real32"),
            ("Duration", "Real32"),
            ("Link task ID", "Int32"),
            ("Update link continously", "bool8"),
            ("Target task ID", "Int32"),
            ("Update target continously", "bool8"),
            ("Smooth to next", "bool8"),
            ("Time of day (-1 means use default)", "Real32"),
            ("FILTER", "EnumString32"),
            ("Noise", "Real32"),
            ("Filter color", "RGB"),
            ("Camera shake", "Real32"),
        ],
    )
}

/// Declares the cutscene fields used by synthetic fixtures.
fn cutscene_declaration() -> RecordedCall {
    flow_declaration(
        "CutScene",
        &[
            ("Run", "VarString"),
            ("Reset", "VarString"),
            ("Start time (seconds)", "Real32"),
            ("Initial run", "bool8"),
            ("Time scale", "Real32"),
        ],
    )
}

/// Declares the conditional container fields used by synthetic fixtures.
fn container_declaration() -> RecordedCall {
    flow_declaration(
        "ConditionalContainer",
        &[
            ("Condition", "VarString"),
            ("Run at start", "VarString"),
            ("Run at stop", "VarString"),
        ],
    )
}

/// Builds one conditional container task with a child placeholder.
fn container_task(condition: &str, start: &str, stop: &str) -> RecordedCall {
    recorded(
        "Task_New",
        &task_new_args(
            3,
            "ConditionalContainer",
            &[
                text(condition),
                text(start),
                text(stop),
                FixtureArg::Nested { calls: Vec::new() },
            ],
        ),
    )
}

/// Builds a CutScene task call with configured run, reset and timing fields.
fn cutscene_task(task_id: i32, run: &str, start: f32, time_scale: f32) -> RecordedCall {
    let args = task_new_args(
        task_id,
        "CutScene",
        &[
            text(run),
            text(""),
            float(start),
            symbol("FALSE"),
            float(time_scale),
            FixtureArg::Nested { calls: Vec::new() },
        ],
    );

    recorded("Task_New", &args)
}

/// Builds a nested ConditionalContainer -> CutScene -> EditCamera fixture.
fn cutscene_calls(
    condition: &str,
    start: &str,
    stop: &str,
    camera_duration: f32,
) -> Vec<RecordedCall> {
    let camera = edit_camera_task(1, [0.0, 0.0, 0.0], camera_duration, true);
    let cutscene = cutscene_task(2, "!CutScene_2.isFinished", 0.0, 1.0);
    let container = container_task(condition, start, stop);

    vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        cutscene_declaration(),
        container_declaration(),
        camera,
        cutscene,
        container,
    ]
}

/// Builds a cutscene with a script-driven break-key skip container.
fn skippable_cutscene_calls() -> Vec<RecordedCall> {
    let variable = recorded(
        "Task_New",
        &task_new_args(
            4,
            "EditVariable",
            &[
                int(0),
                text("EditVariable_4.nValue == 0 && LevelFlow_GetBreakCutSceneKey()"),
            ],
        ),
    );
    let camera = edit_camera_task(1, [0.0, 0.0, 0.0], 5.0, true);
    let cutscene = cutscene_task(2, "!CutScene_2.isFinished", 0.0, 1.0);
    let container = container_task(
        "!CutScene_2.isFinished && !EditVariable_4.nValue",
        "MenuManager_SetEnabled(FALSE) && Game_DisableMusic()",
        "MenuManager_SetEnabled(TRUE) && Game_EnableMusic()",
    );

    vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        cutscene_declaration(),
        container_declaration(),
        flow_declaration(
            "EditVariable",
            &[("Initial value", "Int32"), ("Add", "VarString")],
        ),
        variable,
        camera,
        cutscene,
        container,
    ]
}

fn bool_value(runtime: &MissionFlowRuntime, name: &str) -> bool {
    runtime.symbol(name) == Some(Scalar::Bool { value: true })
}

fn int_value(runtime: &MissionFlowRuntime, name: &str) -> i64 {
    let Scalar::Int { value } = runtime.symbol(name).expect("int symbol") else {
        panic!("{name}: expected int symbol");
    };

    value
}

fn assert_post_cutscene(runtime: &MissionFlowRuntime) {
    assert!(bool_value(runtime, "CutScene_2.isFinished"));
    assert!(int_value(runtime, "CutScene_2.nTick") >= 3);
    assert!(runtime.player_input_enabled());
}

#[test]
fn cutscene_timeline_finishes_from_child_camera_durations_under_parent_container() {
    let calls = cutscene_calls(
        "external.enabled && !CutScene_2.isFinished",
        "Game_DisablePlayerInput()",
        "Game_EnablePlayerInput()",
        0.1,
    );
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.enabled", Scalar::Bool { value: false });
    runtime.step().expect("disabled container tick");
    assert!(runtime.player_input_enabled());
    assert_eq!(int_value(&runtime, "CutScene_2.nTick"), 0);

    runtime.set_symbol("external.enabled", Scalar::Bool { value: true });
    runtime.step().expect("container start tick");
    assert!(!runtime.player_input_enabled());
    assert_eq!(int_value(&runtime, "CutScene_2.nTick"), 0);

    let mut transitions = Vec::new();

    for _ in 0..10 {
        let (_, events) = runtime.step().expect("cutscene tick");

        transitions.extend(events);

        if bool_value(&runtime, "CutScene_2.isFinished") {
            break;
        }
    }

    assert_post_cutscene(&runtime);
    assert!(transitions.iter().any(|event| matches!(
        event,
        MissionFlowTransition::CutSceneFinished { script_name } if script_name == "CutScene_2"
    )));
    assert!(!runtime.cutscene_active());
    assert!(runtime.cutscene_camera_pose().is_none());
}

#[test]
fn cutscene_camera_pose_plays_and_break_key_runs_scripted_stop() {
    let mut runtime = runtime_from_calls(&skippable_cutscene_calls());

    runtime.step().expect("container start tick");
    assert!(!runtime.menu_enabled());
    assert!(!runtime.music_enabled());

    runtime.step().expect("cutscene playback tick");
    assert!(runtime.cutscene_active());

    let pose = runtime
        .cutscene_camera_pose()
        .expect("active cutscene camera pose");
    assert!((pose.position.x).abs() < 1.0e-6);
    assert!((pose.fov_scale - 1.0).abs() < 1.0e-6);

    runtime.set_break_cutscene_key(true);
    runtime.step().expect("break key skip tick");
    assert_eq!(int_value(&runtime, "EditVariable_4.nValue"), 1);
    assert!(runtime.menu_enabled());
    assert!(runtime.music_enabled());
    assert!(!runtime.cutscene_active());
    assert!(runtime.cutscene_camera_pose().is_none());
    assert!(!bool_value(&runtime, "CutScene_2.isFinished"));

    runtime.set_break_cutscene_key(false);
    runtime.step().expect("post-skip tick");
    assert!(!runtime.cutscene_active());
    assert!(!bool_value(&runtime, "CutScene_2.isFinished"));
}
