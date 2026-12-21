//! Unit tests for task expressions and typed task runtime behavior.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::expression::{Expr, ExpressionEnvironment, ExpressionError, Scalar};
use crate::runtime::{
    EventPayload, EventSlot, EventTarget, TaskContext, TaskError, TaskId, TaskRuntime, TaskState,
    TaskTypeId,
};

/// In-memory expression environment backed by a map of references.
struct MapEnvironment {
    /// Reference values keyed by name.
    values: BTreeMap<String, Scalar>,
}

impl ExpressionEnvironment for MapEnvironment {
    fn resolve(&mut self, name: &str) -> Result<Option<Scalar>, ExpressionError> {
        Ok(self.values.get(name).cloned())
    }
}

/// Parses and evaluates one expression with the supplied reference values.
fn eval(source: &str, values: &[(&str, Scalar)]) -> Scalar {
    let expression = Expr::parse(source).expect("valid expression");
    let mut environment = MapEnvironment {
        values: values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    };

    expression
        .evaluate(&mut environment)
        .expect("expression evaluates")
}

/// Builds an empty expression environment.
fn empty_environment() -> MapEnvironment {
    MapEnvironment {
        values: BTreeMap::new(),
    }
}

/// Asserts the recorded task log equals expected strings.
fn assert_log(log: &Rc<RefCell<Vec<String>>>, expected: &[&str]) {
    let actual = log.borrow();
    let lines: Vec<&str> = actual.iter().map(String::as_str).collect();

    assert_eq!(lines, expected);
}

/// Asserts the suffix of the recorded task log starting at one index.
fn assert_log_tail(log: &Rc<RefCell<Vec<String>>>, skip: usize, expected: &[&str]) {
    let actual = log.borrow();
    let lines: Vec<&str> = actual.iter().skip(skip).map(String::as_str).collect();

    assert_eq!(lines, expected);
}

/// Asserts arithmetic precedence and parentheses override evaluation order.
fn assert_arithmetic_precedence() {
    assert_eq!(
        eval("1 + 2 * 3", &[]),
        Scalar::Int { value: 7 },
        "multiplication binds tighter than addition"
    );
    assert_eq!(
        eval("(1 + 2) * 3", &[]),
        Scalar::Int { value: 9 },
        "parentheses override precedence"
    );
}

#[test]
fn expression_parses_precedence_references_and_booleans() {
    assert_arithmetic_precedence();
    assert_eq!(
        eval(
            "Terminal_501.isHacked && this.nTick >= 12",
            &[
                ("Terminal_501.isHacked", Scalar::Bool { value: true },),
                ("this.nTick", Scalar::Int { value: 14 }),
            ]
        ),
        Scalar::Bool { value: true }
    );
    assert_eq!(
        eval(
            "!terminal.isLocked || key.isPressed",
            &[
                ("terminal.isLocked", Scalar::Bool { value: true }),
                ("key.isPressed", Scalar::Bool { value: false }),
            ]
        ),
        Scalar::Bool { value: false }
    );
    assert_eq!(
        eval("false && missing.value", &[]),
        Scalar::Bool { value: false },
        "short-circuit avoids missing reference"
    );
    assert_eq!(
        eval("1.5 + 2", &[]),
        Scalar::Float { value: 3.5 },
        "mixed arithmetic coerces to float"
    );
}

#[test]
fn expression_reports_parse_and_evaluation_errors() {
    let parse_error = Expr::parse("1 + (2 *").expect_err("unterminated expression");

    assert!(parse_error.offset().is_some());

    let expression = Expr::parse("missing.value == 1").expect("valid expression");
    let mut environment = empty_environment();
    let error = expression
        .evaluate(&mut environment)
        .expect_err("missing reference fails");

    assert!(error.message().contains("missing.value"));

    let divide = Expr::parse("4 / 0").expect("valid expression");
    let error = divide
        .evaluate(&mut environment)
        .expect_err("division by zero fails");

    assert!(error.message().contains("division by zero"));
}

/// Recorded task behavior for runtime lifecycle tests.
#[derive(Debug)]
struct Recorder {
    /// Task name included in every log entry.
    name: String,

    /// Shared ordered log entries.
    log: Rc<RefCell<Vec<String>>>,

    /// Optional child type and name created during `on_create`.
    create_child: Option<(TaskTypeId, String)>,

    /// Optional delayed event scheduled during `on_create`.
    schedule_child_event: Option<(u64, i32, TaskId, EventSlot)>,
}

impl Recorder {
    /// Builds a recorder that shares one log.
    fn new(name: &str, log: &Rc<RefCell<Vec<String>>>) -> Self {
        Self {
            name: name.to_owned(),
            log: Rc::clone(log),
            create_child: None,
            schedule_child_event: None,
        }
    }

    /// Builds a recorder that creates one named child during `on_create`.
    fn with_child(
        name: &str,
        log: &Rc<RefCell<Vec<String>>>,
        type_id: TaskTypeId,
        child: &str,
    ) -> Self {
        let mut recorder = Self::new(name, log);

        recorder.create_child = Some((type_id, child.to_owned()));

        recorder
    }
}

impl TaskState for Recorder {
    fn on_create(&mut self, context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        self.log.borrow_mut().push(format!("create:{}", self.name));

        if let Some((type_id, child_name)) = self.create_child.clone() {
            let child = Recorder::new(&child_name, &self.log);
            let id = context.create_child(type_id, None, Box::new(child))?;

            self.log.borrow_mut().push(format!("child={}", id.raw));
        }

        if let Some((delay, priority, target, slot)) = self.schedule_child_event {
            context.schedule_event(
                delay,
                priority,
                EventTarget::Task { id: target },
                slot,
                EventPayload::Int { value: 7 },
            );
        }

        Ok(())
    }

    fn on_update(&mut self, context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        self.log
            .borrow_mut()
            .push(format!("update:{}:{}", self.name, context.tick()));

        if self.name == "root" && context.tick() == 1 {
            context.set_symbol("this.nTick", Scalar::Int { value: 1 });
        }

        Ok(())
    }

    fn on_event(
        &mut self,
        _context: &mut TaskContext<'_>,
        slot: EventSlot,
        payload: &mut EventPayload,
    ) -> Result<(), TaskError> {
        self.log
            .borrow_mut()
            .push(format!("event:{}:{}:{:?}", self.name, slot.raw, payload));

        Ok(())
    }

    fn on_pre_destroy(&mut self, _context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        self.log.borrow_mut().push(format!("pre:{}", self.name));

        Ok(())
    }

    fn on_release(&mut self, _context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        self.log.borrow_mut().push(format!("release:{}", self.name));

        Ok(())
    }
}

/// Registers a derived task type and its base event subscription.
fn register_hierarchy(runtime: &mut TaskRuntime) -> (TaskTypeId, TaskTypeId) {
    let base = runtime.register_type("Base", None).expect("base type");
    let derived = runtime
        .register_type("Derived", Some(base))
        .expect("derived type");
    runtime
        .subscribe(base, EventSlot { raw: 1 })
        .expect("subscribe");

    (base, derived)
}

/// Spawns a root task that creates one derived child during `on_create`.
fn spawn_child(
    runtime: &mut TaskRuntime,
    base: TaskTypeId,
    derived: TaskTypeId,
    log: &Rc<RefCell<Vec<String>>>,
) -> (TaskId, TaskId) {
    let root = runtime
        .create_task(
            base,
            None,
            Some(42),
            Box::new(Recorder::with_child("root", log, derived, "child")),
        )
        .expect("root task");
    let child = runtime.children(root)[0];

    (root, child)
}

#[test]
fn task_registry_inheritance_and_hierarchy_work() {
    let (mut runtime, root, child, log, base, derived) = child_runtime();

    assert!(runtime.is_derived_from(derived, base));
    assert!(runtime.type_accepts_event(derived, EventSlot { raw: 1 }));
    assert!(!runtime.type_accepts_event(derived, EventSlot { raw: 2 }));
    assert_eq!(runtime.type_name(derived), Some("Derived"));
    assert_eq!(runtime.task_by_script_id(42), Some(root));
    assert_eq!(runtime.owner(child), Some(root));
    assert_eq!(
        runtime.create_task(
            base,
            None,
            Some(42),
            Box::new(Recorder::new("duplicate", &log))
        ),
        Err(TaskError::DuplicateScriptId { id: 42 })
    );
}

/// Creates a base/derived runtime with a root that spawns one child.
fn child_runtime() -> (
    TaskRuntime,
    TaskId,
    TaskId,
    Rc<RefCell<Vec<String>>>,
    TaskTypeId,
    TaskTypeId,
) {
    let mut runtime = TaskRuntime::new();
    let (base, derived) = register_hierarchy(&mut runtime);
    let log = Rc::new(RefCell::new(Vec::new()));
    let (root, child) = spawn_child(&mut runtime, base, derived, &log);

    (runtime, root, child, log, base, derived)
}

#[test]
fn task_events_updates_and_destruction_follow_order() {
    let (mut runtime, root, child, log, _, _) = child_runtime();

    runtime.send_event(
        0,
        EventTarget::Task { id: child },
        EventSlot { raw: 1 },
        EventPayload::Int { value: 5 },
    );
    runtime.step().expect("step");
    assert_log(
        &log,
        &[
            "create:root",
            "create:child",
            "child=2",
            "event:child:1:Int { value: 5 }",
            "update:root:1",
            "update:child:1",
        ],
    );

    runtime.destroy_task(root).expect("destroy");
    assert_log_tail(
        &log,
        6,
        &["pre:child", "release:child", "pre:root", "release:root"],
    );
    assert_eq!(runtime.live_task_count(), 0);
    assert_eq!(runtime.task_by_script_id(42), None);
}

/// Schedules four events mixing due ticks, priorities and insertion order.
fn schedule_ordered_timer_events(runtime: &mut TaskRuntime, target: EventTarget, slot: EventSlot) {
    for (due_tick, priority, value) in [(2, 0, 1), (1, 5, 2), (1, 1, 3), (1, 5, 4)] {
        runtime.schedule_event(
            due_tick,
            priority,
            target,
            slot,
            EventPayload::Int { value },
        );
    }
}

#[test]
fn timer_events_are_ordered_by_due_tick_priority_and_sequence() {
    let mut runtime = TaskRuntime::new();
    let type_id = runtime.register_type("Test", None).expect("type");
    let slot = EventSlot { raw: 1 };

    runtime.subscribe(type_id, slot).expect("subscribe");

    let log = Rc::new(RefCell::new(Vec::new()));
    let target = runtime
        .create_task(type_id, None, None, Box::new(Recorder::new("task", &log)))
        .expect("task");
    let event_target = EventTarget::Task { id: target };

    schedule_ordered_timer_events(&mut runtime, event_target, slot);

    runtime.step().expect("tick 1");
    runtime.step().expect("tick 2");

    let events: Vec<String> = log
        .borrow()
        .iter()
        .filter(|entry| entry.starts_with("event:"))
        .cloned()
        .collect();

    assert_eq!(
        events,
        [
            "event:task:1:Int { value: 3 }",
            "event:task:1:Int { value: 2 }",
            "event:task:1:Int { value: 4 }",
            "event:task:1:Int { value: 1 }"
        ]
    );
}

#[test]
fn task_symbols_evaluate_expressions_and_clear_on_destroy() {
    let mut runtime = TaskRuntime::new();
    let type_id = runtime.register_type("Test", None).expect("type");

    let log = Rc::new(RefCell::new(Vec::new()));
    let task = runtime
        .create_task(type_id, None, None, Box::new(Recorder::new("root", &log)))
        .expect("task");

    runtime.step().expect("tick");
    assert_eq!(
        runtime.symbol("this.nTick"),
        Some(&Scalar::Int { value: 1 })
    );
    assert_eq!(
        runtime
            .evaluate_source("this.nTick * 3 >= 3 && TRUE")
            .expect("evaluation"),
        Scalar::Bool { value: true }
    );

    runtime.destroy_task(task).expect("destroy");
    assert_eq!(runtime.symbol("this.nTick"), None);
    assert!(matches!(
        runtime.evaluate_source("this.nTick"),
        Err(TaskError::Expression { .. })
    ));

    let _: Option<TaskId> = runtime.roots().first().copied();
}
