//! Unit tests for task lifecycle script execution and shared runtime expressions.

use std::cell::RefCell;
use std::rc::Rc;

use igix_qvm::{BootstrapError, ScriptRuntime, Value, VmArguments};
use igix_test_support::build_qvm_file;

use crate::expression::Scalar;
use crate::runtime::{EventPayload, EventSlot, EventTarget, TaskId, TaskRuntime, TaskTypeId};

use crate::{ScriptTask, evaluate_runtime_expression};

/// Native handler recording one script invocation in runtime state.
fn tick_handler(
    runtime: &mut ScriptRuntime<Vec<String>>,
    _arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    runtime.state_mut().push("tick".to_owned());

    Ok(Value::Unit)
}

/// Builds a script calling the zero-argument native `Tick` handler once.
fn tick_script() -> Vec<u8> {
    build_qvm_file(&[0x0d, 0, 0x18, 0, 0, 0, 0, 0x12, 0x00], &["Tick"], &[])
}

/// Creates a script runtime with the `Tick` handler registered.
fn registered_runtime() -> Rc<RefCell<ScriptRuntime<Vec<String>>>> {
    let runtime = Rc::new(RefCell::new(ScriptRuntime::new(Vec::new())));

    runtime
        .borrow_mut()
        .registry_mut()
        .register_function("Tick", tick_handler)
        .expect("register Tick");

    runtime
}

/// Creates a task runtime with one subscribed scripted task type.
fn subscribed_tasks() -> (TaskRuntime, TaskTypeId) {
    let mut tasks = TaskRuntime::new();
    let type_id = tasks.register_type("Scripted", None).expect("task type");

    tasks
        .subscribe(type_id, EventSlot { raw: 1 })
        .expect("subscribe");

    (tasks, type_id)
}

/// Dispatches the subscribed event slot to one script task.
fn dispatch_tick_event(tasks: &mut TaskRuntime, id: TaskId) {
    tasks.send_event(
        0,
        EventTarget::Task { id },
        EventSlot { raw: 1 },
        EventPayload::None,
    );
    tasks.dispatch_due_events().expect("dispatch event");
}

/// Creates one script task under the subscribed scripted type.
fn create_script_task(
    tasks: &mut TaskRuntime,
    type_id: TaskTypeId,
    task: ScriptTask<Vec<String>>,
) -> TaskId {
    tasks
        .create_task(type_id, None, Some(1), Box::new(task))
        .expect("create script task")
}

#[test]
fn script_task_runs_on_create_update_event_and_releases_scope() {
    let runtime = registered_runtime();
    let (mut tasks, type_id) = subscribed_tasks();

    let task = ScriptTask::builder()
        .runtime(Rc::clone(&runtime))
        .logical_path("test/task.qvm")
        .bytes(tick_script())
        .on_update(true)
        .on_event(true)
        .build();
    let scope = task.scope();

    assert!(runtime.borrow().symbols().has_scope(scope));

    let id = create_script_task(&mut tasks, type_id, task);

    assert_eq!(runtime.borrow().state().len(), 1);

    tasks.step().expect("update script task");
    assert_eq!(runtime.borrow().state().len(), 2);

    dispatch_tick_event(&mut tasks, id);
    assert_eq!(runtime.borrow().state().len(), 3);

    tasks.destroy_task(id).expect("destroy script task");
    assert!(!runtime.borrow().symbols().has_scope(scope));
}

#[test]
fn script_task_defaults_to_one_create_run_and_opt_in_recurring_callbacks() {
    let script_runtime = registered_runtime();
    let (mut runtime_tasks, script_type) = subscribed_tasks();

    let task = ScriptTask::builder()
        .runtime(Rc::clone(&script_runtime))
        .logical_path("test/task.qvm")
        .bytes(tick_script())
        .build();
    let task_id = create_script_task(&mut runtime_tasks, script_type, task);

    assert_eq!(script_runtime.borrow().state().len(), 1);

    runtime_tasks.step().expect("update script task");
    assert_eq!(script_runtime.borrow().state().len(), 1);

    dispatch_tick_event(&mut runtime_tasks, task_id);
    assert_eq!(script_runtime.borrow().state().len(), 1);

    runtime_tasks
        .destroy_task(task_id)
        .expect("destroy script task");
}

#[test]
fn shared_runtime_evaluates_expression_with_symbols_and_constants() {
    let runtime = Rc::new(RefCell::new(ScriptRuntime::new(())));

    runtime
        .borrow_mut()
        .set_global_symbol("count", Value::int(3));

    let result = evaluate_runtime_expression(&runtime, "count + 2 == 5 && TRUE")
        .expect("evaluate runtime expression");

    assert_eq!(result, Scalar::Bool { value: true });
}
