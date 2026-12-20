//! Shared synthetic mission-flow task fixtures.

use igix_qvm::RecordedCall;

use crate::flow::MissionFlowRuntime;
use crate::mission::project_mission_gameplay;
use crate::tests::fixtures::{FixtureArg, declaration_args, int, recorded, text};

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

/// Builds a mission-flow runtime from synthetic recorded callbacks.
pub(crate) fn runtime_from_calls(calls: &[RecordedCall]) -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(calls).expect("mission data");
    let projected = project_mission_gameplay(&data).expect("projected");

    MissionFlowRuntime::from_mission(&data, &projected).expect("runtime")
}
