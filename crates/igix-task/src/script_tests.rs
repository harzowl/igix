//! Unit tests for task lifecycle script execution and shared runtime expressions.

use std::cell::RefCell;
use std::rc::Rc;

use igix_qvm::{BootstrapError, ScriptRuntime, Value, VmArguments};
use igix_test_support::build_qvm_file;

use crate::expression::Scalar;
use crate::runtime::{EventPayload, EventSlot, EventTarget, TaskRuntime};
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

#[test]
fn script_task_runs_on_create_update_event_and_releases_scope() {
    let runtime = Rc::new(RefCell::new(ScriptRuntime::new(Vec::new())));

    runtime
        .borrow_mut()
        .registry_mut()
        .register_function("Tick", tick_handler)
        .expect("register Tick");

    let mut tasks = TaskRuntime::new();
    let type_id = tasks.register_type("Scripted", None).expect("task type");

    tasks
        .subscribe(type_id, EventSlot { raw: 1 })
        .expect("subscribe");

    let task = ScriptTask::new(Rc::clone(&runtime), "test/task.qvm", tick_script());
    let scope = task.scope();

    assert!(runtime.borrow().symbols().has_scope(scope));

    let id = tasks
        .create_task(type_id, None, Some(1), Box::new(task))
        .expect("create script task");

    assert_eq!(runtime.borrow().state().len(), 1);

    tasks.step().expect("update script task");
    assert_eq!(runtime.borrow().state().len(), 2);

    tasks.send_event(
        0,
        EventTarget::Task { id },
        EventSlot { raw: 1 },
        EventPayload::None,
    );
    tasks.dispatch_due_events().expect("dispatch event");
    assert_eq!(runtime.borrow().state().len(), 3);

    tasks.destroy_task(id).expect("destroy script task");
    assert!(!runtime.borrow().symbols().has_scope(scope));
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
