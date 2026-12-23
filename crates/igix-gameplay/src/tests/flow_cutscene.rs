//! Script-driven cutscene timeline, camera playback, skipping and container gating tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::{MissionFlowRuntime, MissionFlowTransition};
use crate::tests::fixtures::{
    FixtureArg, float, int, manifest_args, recorded, symbol, task_new_args, text,
};
use crate::tests::flow_support::flow_task_record;
use crate::tests::flow_support::{
    EditCameraEffects, cutscene_call, cutscene_declaration, edit_camera_call,
    edit_camera_declaration, edit_camera_linked_call, flow_declaration, runtime_from_calls,
    runtime_from_data,
};

/// Builds one complete `EditCamera` task call with default presentation fields.
fn edit_camera_task(
    task_id: i32,
    position: [f32; 3],
    duration: f32,
    smooth_to_next: bool,
) -> RecordedCall {
    edit_camera_call(
        task_id,
        position,
        duration,
        smooth_to_next,
        EditCameraEffects {
            filter: "CAMERAFILTER_TYPE_NONE",
            color: [0.0; 3],
            noise: 0.5,
            shake: 0.0,
            time_of_day: -1.0,
        },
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
    cutscene_call(task_id, run, [start, time_scale, 0.7, 0.0, 0.0], 1)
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
        let step = runtime.step().expect("cutscene tick");

        transitions.extend(step.transitions);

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

/// Builds one `EditCamera` fixture with configurable filter and camera effects.
fn edit_camera_presentation_task(
    task_id: i32,
    filter: &str,
    color: [f32; 3],
    noise: f32,
    shake: f32,
) -> RecordedCall {
    edit_camera_call(
        task_id,
        [0.0; 3],
        4.0,
        true,
        EditCameraEffects {
            filter,
            color,
            noise,
            shake,
            time_of_day: -1.0,
        },
    )
}

/// Builds one `CutScene` fixture with explicit viewport fade durations.
fn cutscene_task_with_viewport(
    task_id: i32,
    run: &str,
    viewport_height: f32,
    fade_in: f32,
    fade_out: f32,
) -> RecordedCall {
    cutscene_call(
        task_id,
        run,
        [0.0, 1.0, viewport_height, fade_in, fade_out],
        1,
    )
}

#[test]
fn cutscene_exposes_viewport_fade_filter_strength_color_and_shake() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        cutscene_declaration(),
        edit_camera_presentation_task(
            1,
            "CAMERAFILTER_TYPE_BAND_UPDATE",
            [0.25, 0.5, 0.75],
            0.65,
            0.02,
        ),
        cutscene_task_with_viewport(2, "!CutScene_2.isFinished", 0.7, 1.0, 1.0),
    ];
    let mut runtime = runtime_from_calls(&calls);

    runtime.advance(0.5).expect("half-second cutscene tick");

    let pose = runtime
        .cutscene_camera_pose()
        .expect("active cutscene camera pose");
    assert!((pose.viewport_height_factor - 0.85).abs() < 1.0e-6);
    assert_eq!(
        pose.filter_mode,
        crate::flow::CutsceneFilterMode::BandUpdate
    );
    assert!((pose.filter_color.red - 0.25).abs() < 1.0e-6);
    assert!((pose.filter_color.green - 0.5).abs() < 1.0e-6);
    assert!((pose.filter_color.blue - 0.75).abs() < 1.0e-6);
    assert!((pose.effects.noise - 0.65).abs() < 1.0e-6);
    assert!((pose.effects.camera_shake - 0.02).abs() < 1.0e-6);
    assert!((pose.playback_seconds - 0.5).abs() < 1.0e-6);

    runtime.advance(1.5).expect("mid cutscene tick");

    let pose = runtime
        .cutscene_camera_pose()
        .expect("mid cutscene camera pose");
    assert!((pose.viewport_height_factor - 0.7).abs() < 1.0e-6);

    runtime.advance(1.5).expect("fade-out cutscene tick");

    let pose = runtime
        .cutscene_camera_pose()
        .expect("fade-out cutscene camera pose");
    assert!((pose.viewport_height_factor - 0.85).abs() < 1.0e-6);
}

#[test]
fn cutscene_rejects_unknown_camera_filter_token() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        cutscene_declaration(),
        edit_camera_presentation_task(1, "CAMERAFILTER_TYPE_UNKNOWN", [0.0; 3], 0.0, 0.0),
        cutscene_task_with_viewport(2, "!CutScene_2.isFinished", 0.7, 0.0, 0.0),
    ];
    let data = igix_mission::MissionData::extract(&calls).expect("mission data");
    let error = runtime_from_data(&data).expect_err("unknown filter must fail closed");

    assert!(
        error.reason().contains("CAMERAFILTER_TYPE_UNKNOWN"),
        "{}",
        error.reason()
    );
}

/// Builds a mission fixture with the shared manifest and container declaration.
fn container_calls(mut tasks: Vec<RecordedCall>) -> Vec<RecordedCall> {
    let mut calls = vec![
        recorded("DefineMission", &manifest_args()),
        container_declaration(),
    ];

    calls.append(&mut tasks);

    calls
}

/// Builds one conditional container with one nested placeholder child.
fn container_with_child(task_id: i32, condition: &str) -> RecordedCall {
    flow_task_record(
        task_id,
        "ConditionalContainer",
        "",
        &[
            text(condition),
            text(""),
            text(""),
            FixtureArg::Nested { calls: Vec::new() },
        ],
    )
}

#[test]
fn conditional_container_gates_all_descendant_raw_tasks() {
    let calls = container_calls(vec![
        flow_task_record(30, "MysteryTask", "", &[]),
        container_with_child(11, "external.open && !external.hidden"),
        container_with_child(10, "external.open"),
    ]);
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.set_symbol("external.hidden", Scalar::Bool { value: false });
    runtime.step().expect("closed outer container tick");
    assert_eq!(runtime.container_hidden_raw_tasks(), vec![0, 1]);
    assert!(!runtime.raw_task_container_enabled(0));

    runtime.set_symbol("external.open", Scalar::Bool { value: true });
    runtime.step().expect("open container tick");
    assert!(runtime.container_hidden_raw_tasks().is_empty());
    assert!(runtime.raw_task_container_enabled(0));

    runtime.set_symbol("external.hidden", Scalar::Bool { value: true });
    runtime.step().expect("closed inner container tick");
    assert_eq!(runtime.container_hidden_raw_tasks(), vec![0]);
    assert!(!runtime.raw_task_container_enabled(0));
    assert!(runtime.raw_task_container_enabled(1));
}

#[test]
fn complementary_conditional_containers_select_one_alternate_child() {
    let calls = container_calls(vec![
        flow_task_record(30, "MysteryTask", "", &[]),
        container_with_child(11, "external.before_split"),
        flow_task_record(31, "MysteryTask", "", &[]),
        container_with_child(10, "!ConditionalContainer_11.isRun"),
    ]);
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.before_split", Scalar::Bool { value: true });
    runtime.step().expect("first alternate tick");
    assert_eq!(runtime.container_hidden_raw_tasks(), vec![2]);
    assert!(runtime.raw_task_container_enabled(0));
    assert!(!runtime.raw_task_container_enabled(2));

    runtime.set_symbol("external.before_split", Scalar::Bool { value: false });
    runtime.step().expect("second alternate tick");
    assert_eq!(runtime.container_hidden_raw_tasks(), vec![0]);
    assert!(!runtime.raw_task_container_enabled(0));
    assert!(runtime.raw_task_container_enabled(2));
}

/// Declares the AnimTask fields used by the container gating fixture.
fn anim_task_declaration() -> RecordedCall {
    flow_declaration(
        "AnimTask",
        &[
            ("Position", "ObjectPos"),
            ("Orientation", "Real32x9"),
            ("TargetID", "Int32"),
            ("Run", "VarString"),
            ("Initial run", "bool8"),
            ("AnimData", "AnimData"),
        ],
    )
}

/// Builds a container-gated child AnimTask carrying a constant true Run field.
fn gated_anim_task_calls() -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        anim_task_declaration(),
        container_declaration(),
        flow_task_record(10, "Mystery", "", &[]),
        flow_task_record(
            1,
            "AnimTask",
            "",
            &[
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                float(0.0),
                int(10),
                text("1"),
                symbol("FALSE"),
                int(2),
                int(0),
                float(1.0),
                int(32),
                float(1.0),
            ],
        ),
        recorded(
            "Task_New",
            &task_new_args(
                3,
                "ConditionalContainer",
                &[
                    text("external.gate"),
                    text(""),
                    text(""),
                    FixtureArg::Nested { calls: Vec::new() },
                ],
            ),
        ),
    ]
}

/// Asserts one gated drive emits no dispatch until its container enables.
fn assert_gated_drive(runtime: &mut MissionFlowRuntime, enabled: bool) {
    runtime.set_symbol("external.gate", Scalar::Bool { value: enabled });
    runtime.step().expect("container tick");
    runtime.step().expect("child tick");

    let drive = runtime.anim_task_drives().remove(0);

    if enabled {
        assert!(drive.running);
        assert_eq!(drive.dispatches.len(), 1);
        assert_eq!(drive.dispatches[0].dispatch_count, 0);
    } else {
        assert!(!drive.running);
        assert!(drive.dispatches.is_empty());
    }
}

#[test]
fn conditional_container_gates_child_anim_task_dispatches() {
    let mut runtime = runtime_from_calls(&gated_anim_task_calls());

    assert_gated_drive(&mut runtime, false);
    assert_gated_drive(&mut runtime, true);
    assert_gated_drive(&mut runtime, false);
}

/// Builds one active linked-camera cutscene runtime with a marker task.
fn linked_cutscene_runtime() -> MissionFlowRuntime {
    use crate::flow::TaskRotation;

    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("Marker", &[("Position", "ObjectPos")]),
        flow_task_record(
            7,
            "Marker",
            "Marker_7",
            &[float(0.0), float(0.0), float(0.0)],
        ),
        edit_camera_declaration(),
        cutscene_declaration(),
        edit_camera_linked_call(
            1,
            [4096.0, 0.0, 0.0],
            1.0,
            false,
            7,
            EditCameraEffects {
                filter: "CAMERAFILTER_TYPE_NONE",
                color: [0.0; 3],
                noise: 0.5,
                shake: 0.0,
                time_of_day: -1.0,
            },
        ),
        cutscene_task(2, "!CutScene_2.isFinished", 0.0, 1.0),
    ];
    let mut runtime = runtime_from_calls(&calls);

    runtime.seed_task_rotation(7, TaskRotation::from_components(0.0, 0.0, 0.0, 1.0));

    runtime
}

#[test]
fn cutscene_linked_camera_follows_task_rotation_about_initial_pose() {
    use crate::flow::TaskRotation;
    use crate::player::WorldVector;

    let mut runtime = linked_cutscene_runtime();

    runtime.advance(0.1).expect("initial camera sample");

    let initial = runtime
        .cutscene_camera_pose()
        .expect("active linked camera pose");

    assert!((initial.position.x - 1.0).abs() < 1.0e-6);
    assert!(initial.position.y.abs() < 1.0e-6);
    assert!(initial.position.z.abs() < 1.0e-6);

    runtime.set_task_position(7, WorldVector::new(0.0, 0.0, 2.0));

    let half_turn = std::f32::consts::FRAC_1_SQRT_2;
    runtime.set_task_rotation(
        7,
        TaskRotation::from_components(0.0, half_turn, 0.0, half_turn),
    );
    runtime.advance(0.1).expect("rotated camera sample");

    let rotated = runtime
        .cutscene_camera_pose()
        .expect("active rotated camera pose");

    assert!(rotated.position.x.abs() < 1.0e-5);
    assert!(rotated.position.y.abs() < 1.0e-5);
    assert!((rotated.position.z - 1.0).abs() < 1.0e-5);

    let expected_forward =
        WorldVector::new(initial.forward.z, initial.forward.y, -initial.forward.x);
    assert!((rotated.forward.x - expected_forward.x).abs() < 1.0e-5);
    assert!((rotated.forward.y - expected_forward.y).abs() < 1.0e-5);
    assert!((rotated.forward.z - expected_forward.z).abs() < 1.0e-5);
}

/// Declares the full CutScene schema including expression blocks and time of day.
fn full_cutscene_declaration() -> RecordedCall {
    flow_declaration(
        "CutScene",
        &[
            ("Position", "ObjectPos"),
            ("Orientation", "Real32x9"),
            ("Run", "VarString"),
            ("Reset", "VarString"),
            ("Time delta (seconds)", "VarString"),
            ("Start time (seconds)", "Real32"),
            ("Initial run", "bool8"),
            ("Time scale", "Real32"),
            ("Viewport height factor", "Real32"),
            ("Viewport height factor fade in time", "Real32"),
            ("Viewport height factor fade out time", "Real32"),
            ("Time of day", "Real32"),
            ("Start expression", "VarString"),
            ("Stop expression", "VarString"),
        ],
    )
}

/// Builds one full CutScene task with explicit time-delta expression and time of day.
fn full_cutscene_task(
    task_id: i32,
    time_delta: &str,
    time_of_day: f32,
    children: usize,
) -> RecordedCall {
    let mut values = vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("!CutScene_2.isFinished"),
        text("FALSE"),
        text(time_delta),
        float(0.0),
        symbol("TRUE"),
        float(1.0),
        float(0.7),
        float(0.0),
        float(0.0),
        float(time_of_day),
        text(""),
        text(""),
    ];

    for _ in 0..children {
        values.push(FixtureArg::Nested { calls: Vec::new() });
    }

    flow_task_record(task_id, "CutScene", &format!("CutScene_{task_id}"), &values)
}

#[test]
fn cutscene_time_delta_expression_drives_playback_and_fails_closed() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        full_cutscene_declaration(),
        edit_camera_task(1, [0.0, 0.0, 0.0], 4.0, true),
        full_cutscene_task(2, "external.delta", 12.0, 1),
    ];
    let mut runtime = runtime_from_calls(&calls);

    runtime.set_symbol("external.delta", Scalar::Float { value: 0.25 });
    runtime
        .advance(0.1)
        .expect("expanded time-delta cutscene tick");

    let pose = runtime
        .cutscene_camera_pose()
        .expect("active time-delta cutscene pose");

    assert!((pose.playback_seconds - 0.25).abs() < 1.0e-6);

    runtime.set_symbol(
        "external.delta",
        Scalar::Text {
            value: "not numeric".to_owned(),
        },
    );

    let error = runtime
        .advance(0.1)
        .expect_err("non-numeric time delta must fail closed");

    assert!(error.reason().contains("Time delta"), "{}", error.reason());
}

/// Builds an EditCamera with the default filter and explicit time of day.
fn edit_camera_time_of_day(task_id: i32, time_of_day: f32, smooth: bool) -> RecordedCall {
    edit_camera_call(
        task_id,
        [0.0, 0.0, 0.0],
        2.0,
        smooth,
        EditCameraEffects {
            filter: "CAMERAFILTER_TYPE_NONE",
            color: [0.0; 3],
            noise: 0.0,
            shake: 0.0,
            time_of_day,
        },
    )
}

#[test]
fn cutscene_interpolates_camera_time_of_day_with_cutscene_default() {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        full_cutscene_declaration(),
        edit_camera_time_of_day(10, -1.0, true),
        edit_camera_time_of_day(11, 18.0, false),
        full_cutscene_task(2, "", 12.0, 2),
    ];
    let mut runtime = runtime_from_calls(&calls);

    runtime.advance(0.0).expect("initial time-of-day sample");
    assert!(
        (runtime
            .cutscene_camera_pose()
            .expect("initial cutscene camera pose")
            .time_of_day
            - 12.0)
            .abs()
            < 1.0e-6
    );

    runtime.advance(2.0).expect("second time-of-day sample");
    assert!(
        (runtime
            .cutscene_camera_pose()
            .expect("second cutscene camera pose")
            .time_of_day
            - 18.0)
            .abs()
            < 1.0e-6
    );
}
