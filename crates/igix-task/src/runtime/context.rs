//! Task callback context passed to task behaviors.

use crate::expression::Scalar;

use super::TaskRuntime;
use super::types::{
    EventPayload, EventSlot, EventTarget, TaskError, TaskId, TaskState, TaskTypeId,
};

/// Context passed to task behavior callbacks.
pub struct TaskContext<'a> {
    /// Mutable runtime state.
    runtime: &'a mut TaskRuntime,

    /// Identifier of the task currently receiving this callback.
    current: TaskId,
}

impl<'a> TaskContext<'a> {
    /// Creates a context bound to one task callback.
    pub(crate) fn new(runtime: &'a mut TaskRuntime, current: TaskId) -> Self {
        Self { runtime, current }
    }

    /// Returns the current task identifier.
    #[must_use]
    pub fn current_task(&self) -> TaskId {
        self.current
    }

    /// Returns the current runtime tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }

    /// Returns the number of live tasks.
    #[must_use]
    pub fn live_task_count(&self) -> usize {
        self.runtime.live_task_count()
    }

    /// Creates a child task owned by the current task.
    pub fn create_child(
        &mut self,
        type_id: TaskTypeId,
        script_id: Option<i32>,
        state: Box<dyn TaskState>,
    ) -> Result<TaskId, TaskError> {
        self.runtime
            .create_task(type_id, Some(self.current), script_id, state)
    }

    /// Destroys a task by id.
    pub fn destroy_task(&mut self, id: TaskId) -> Result<(), TaskError> {
        self.runtime.destroy_task(id)
    }

    /// Schedules an event at a future tick.
    pub fn schedule_event(
        &mut self,
        delay_ticks: u64,
        priority: i32,
        target: EventTarget,
        slot: EventSlot,
        payload: EventPayload,
    ) {
        self.runtime
            .schedule_event(delay_ticks, priority, target, slot, payload);
    }

    /// Sends an immediate event.
    pub fn send_event(
        &mut self,
        priority: i32,
        target: EventTarget,
        slot: EventSlot,
        payload: EventPayload,
    ) {
        self.runtime.send_event(priority, target, slot, payload);
    }

    /// Sets a symbol owned by the current task.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Scalar) {
        self.runtime
            .set_task_symbol(self.current, name.into(), value);
    }

    /// Returns a script symbol value.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<&Scalar> {
        self.runtime.symbol(name)
    }

    /// Returns direct children of the current task.
    #[must_use]
    pub fn children(&self) -> &[TaskId] {
        self.runtime.children(self.current)
    }

    /// Evaluates an expression source against current symbols.
    pub fn evaluate_source(&mut self, source: &str) -> Result<Scalar, TaskError> {
        self.runtime.evaluate_source(source)
    }

    /// Restores task state after a callback when the task still exists.
    pub(crate) fn restore_state(&mut self, state: Box<dyn TaskState>) {
        if !self.runtime.is_alive(self.current) {
            return;
        }

        let Some(record) = self.runtime.task_mut(self.current) else {
            return;
        };

        if record.state.is_none() {
            record.state = Some(state);
        }
    }
}

impl TaskRuntime {
    /// Runs one behavior callback while temporarily removing and restoring task state.
    pub(crate) fn run_state_callback<R>(
        &mut self,
        id: TaskId,
        callback: impl FnOnce(&mut dyn TaskState, &mut TaskContext<'_>) -> Result<R, TaskError>,
    ) -> Result<R, TaskError> {
        let mut state = take_task_state(self, id)?;
        let mut context = TaskContext::new(self, id);
        let result = callback(state.as_mut(), &mut context);

        context.restore_state(state);

        result
    }
}

/// Removes one live task state before invoking a callback.
fn take_task_state(runtime: &mut TaskRuntime, id: TaskId) -> Result<Box<dyn TaskState>, TaskError> {
    runtime
        .task_mut(id)
        .and_then(|record| record.state.take())
        .ok_or(TaskError::UnknownTask { id })
}
