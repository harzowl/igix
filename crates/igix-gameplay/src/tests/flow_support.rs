//! Shared synthetic mission-flow task fixtures.

use igix_qvm::RecordedCall;

use crate::flow::MissionFlowRuntime;
use crate::mission::MissionGameplayData;
use crate::tests::fixtures::{
    FixtureArg, declaration_args, float, int, recorded, symbol, task_new_args, text,
};

/// Builds one synthetic `Task_DeclareParameters` callback.
pub(crate) fn flow_declaration(type_name: &str, fields: &[(&str, &str)]) -> RecordedCall {
    recorded(
        "Task_DeclareParameters",
        &declaration_args(type_name, fields),
    )
}

/// Builds one synthetic `Task_New` record with a task id, type and script name.
pub(crate) fn flow_task_record(
    task_id: i32,
    type_name: &str,
    script_name: &str,
    values: &[FixtureArg],
) -> RecordedCall {
    let mut args = vec![int(task_id), text(type_name), text(script_name)];

    args.extend_from_slice(values);

    recorded("Task_New", &args)
}

/// Builds one conditional container wrapping one child unit placeholder.
pub(crate) fn container_with_child(task_id: i32, condition: &str) -> RecordedCall {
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

/// Projects mission data and builds its mission-flow runtime.
pub(crate) fn runtime_from_data(
    data: &igix_mission::MissionData,
) -> Result<MissionFlowRuntime, crate::GameplayError> {
    let projected = MissionGameplayData::project(data)?;

    MissionFlowRuntime::builder()
        .data(data)
        .projected(&projected)
        .build()
}

/// Builds a mission-flow runtime from synthetic recorded callbacks.
pub(crate) fn runtime_from_calls(calls: &[RecordedCall]) -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(calls).expect("mission data");

    runtime_from_data(&data).expect("runtime")
}

/// Declares the complete `EditCamera` product field schema.
pub(crate) fn edit_camera_declaration() -> RecordedCall {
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

/// Filter and camera-effect values attached to one synthetic `EditCamera`.
pub(crate) struct EditCameraEffects<'a> {
    /// Authored `CAMERAFILTER_TYPE_*` token.
    pub(crate) filter: &'a str,

    /// Authored RGB filter tint.
    pub(crate) color: [f32; 3],

    /// Authored noise or filter strength.
    pub(crate) noise: f32,

    /// Authored camera-shake strength.
    pub(crate) shake: f32,

    /// Authored camera time of day in hours, or negative to use the cutscene default.
    pub(crate) time_of_day: f32,
}

/// Builds one complete `EditCamera` task call with all declared fields.
fn edit_camera_call_with_link(
    task_id: i32,
    position: [f32; 3],
    duration: f32,
    smooth_to_next: bool,
    link_task_id: i32,
    effects: EditCameraEffects<'_>,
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
        int(link_task_id),
        symbol("TRUE"),
        int(-1),
        symbol("TRUE"),
        symbol(if smooth_to_next { "TRUE" } else { "FALSE" }),
        float(effects.time_of_day),
        text(effects.filter),
        float(effects.noise),
        float(effects.color[0]),
        float(effects.color[1]),
        float(effects.color[2]),
        float(effects.shake),
    ]);

    recorded("Task_New", &args)
}

/// Builds one complete `EditCamera` task call with all declared fields.
pub(crate) fn edit_camera_call(
    task_id: i32,
    position: [f32; 3],
    duration: f32,
    smooth_to_next: bool,
    effects: EditCameraEffects<'_>,
) -> RecordedCall {
    edit_camera_call_with_link(task_id, position, duration, smooth_to_next, -1, effects)
}

/// Builds one `EditCamera` task linked to a moving mission task.
pub(crate) fn edit_camera_linked_call(
    task_id: i32,
    position: [f32; 3],
    duration: f32,
    smooth_to_next: bool,
    link_task_id: i32,
    effects: EditCameraEffects<'_>,
) -> RecordedCall {
    edit_camera_call_with_link(
        task_id,
        position,
        duration,
        smooth_to_next,
        link_task_id,
        effects,
    )
}

/// Declares the cutscene fields used by synthetic fixtures.
pub(crate) fn cutscene_declaration() -> RecordedCall {
    flow_declaration(
        "CutScene",
        &[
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
        ],
    )
}

/// Builds one CutScene task call with configured timing and child units.
pub(crate) fn cutscene_call(
    task_id: i32,
    run: &str,
    timing: [f32; 5],
    children: usize,
) -> RecordedCall {
    let mut fields = vec![
        text(run),
        text(""),
        text(""),
        float(timing[0]),
        symbol("FALSE"),
        float(timing[1]),
        float(timing[2]),
        float(timing[3]),
        float(timing[4]),
        float(0.0),
    ];

    for _ in 0..children {
        fields.push(FixtureArg::Nested { calls: Vec::new() });
    }

    recorded("Task_New", &task_new_args(task_id, "CutScene", &fields))
}
