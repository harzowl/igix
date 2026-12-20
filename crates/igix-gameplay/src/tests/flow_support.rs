//! Shared synthetic mission-flow task fixtures.

use igix_qvm::RecordedCall;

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
