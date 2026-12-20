//! Event scheduling, deterministic dispatch, ticking and expression evaluation.

use crate::expression::{Expr, ExpressionEnvironment, ExpressionError, Scalar};

use super::TaskRuntime;
use super::context::run_state_callback;
use super::state::QueuedEvent;
use super::types::{EventPayload, EventSlot, EventTarget, TaskError, TaskId};

impl TaskRuntime {
    /// Queues an event for a target at a future tick.
    pub fn schedule_event(
        &mut self,
        delay_ticks: u64,
        priority: i32,
        target: EventTarget,
        slot: EventSlot,
        payload: EventPayload,
    ) {
        let sequence = self.next_sequence;

        self.next_sequence += 1;
        self.events.push(QueuedEvent {
            due_tick: self.tick.saturating_add(delay_ticks),
            priority,
            sequence,
            target,
            slot,
            payload,
        });
    }

    /// Queues an immediate event for a target.
    pub fn send_event(
        &mut self,
        priority: i32,
        target: EventTarget,
        slot: EventSlot,
        payload: EventPayload,
    ) {
        self.schedule_event(0, priority, target, slot, payload);
    }

    /// Advances one 30 Hz tick: increments tick, dispatches due events, then updates tasks.
    pub fn step(&mut self) -> Result<(), TaskError> {
        self.tick = self.tick.wrapping_add(1);
        self.dispatch_due_events()?;

        self.update_all_tasks()
    }

    /// Updates every live task in creation order.
    fn update_all_tasks(&mut self) -> Result<(), TaskError> {
        let ids: Vec<TaskId> = self
            .tasks
            .iter()
            .flatten()
            .filter(|record| record.alive)
            .map(|record| record.id)
            .collect();

        for id in ids {
            if self.is_alive(id) {
                self.run_update_callback(id)?;
            }
        }

        Ok(())
    }

    /// Runs on_update on one task while preserving state across reentrant calls.
    fn run_update_callback(&mut self, id: TaskId) -> Result<(), TaskError> {
        run_state_callback(self, id, |state, context| state.on_update(context))
    }

    /// Dispatches all events due at or before the current tick.
    pub fn dispatch_due_events(&mut self) -> Result<(), TaskError> {
        while let Some(event) = self.events.peek() {
            if event.due_tick > self.tick {
                break;
            }

            let Some(event) = self.events.pop() else {
                break;
            };

            self.dispatch_event(event)?;
        }

        Ok(())
    }

    /// Dispatches one queued event to its target scope.
    fn dispatch_event(&mut self, event: QueuedEvent) -> Result<(), TaskError> {
        match event.target {
            EventTarget::Task { id } => self.deliver_event(id, event.slot, event.payload),
            EventTarget::Children { id } => self.deliver_children(id, event.slot, event.payload),
            EventTarget::Subtree { id } => self.deliver_subtree(id, event.slot, event.payload),
        }
    }

    /// Delivers an event to all direct children of one task.
    fn deliver_children(
        &mut self,
        id: TaskId,
        slot: EventSlot,
        payload: EventPayload,
    ) -> Result<(), TaskError> {
        let children = self.children(id).to_vec();

        for child in children {
            if self.is_alive(child) {
                self.deliver_event(child, slot, payload.clone())?;
            }
        }

        Ok(())
    }

    /// Delivers an event recursively to one task subtree.
    fn deliver_subtree(
        &mut self,
        id: TaskId,
        slot: EventSlot,
        payload: EventPayload,
    ) -> Result<(), TaskError> {
        if !self.is_alive(id) {
            return Ok(());
        }

        let children = self.children(id).to_vec();

        self.deliver_event(id, slot, payload.clone())?;

        for child in children {
            if self.is_alive(child) {
                self.deliver_subtree(child, slot, payload.clone())?;
            }
        }

        Ok(())
    }

    /// Delivers one event to a task when its type or a base type subscribes.
    fn deliver_event(
        &mut self,
        id: TaskId,
        slot: EventSlot,
        mut payload: EventPayload,
    ) -> Result<(), TaskError> {
        let Some(type_id) = self.task_type(id) else {
            return Ok(());
        };

        if !self.type_accepts_event(type_id, slot) {
            return Ok(());
        }

        run_state_callback(self, id, |state, context| {
            state.on_event(context, slot, &mut payload)
        })
    }

    /// Evaluates an expression AST against current runtime symbols.
    pub fn evaluate(&mut self, expression: &Expr) -> Result<Scalar, TaskError> {
        let mut environment = RuntimeEnvironment { runtime: self };

        expression
            .evaluate(&mut environment)
            .map_err(|error| TaskError::Expression { error })
    }

    /// Parses and evaluates an expression source against current runtime symbols.
    pub fn evaluate_source(&mut self, source: &str) -> Result<Scalar, TaskError> {
        let expression = Expr::parse(source)?;

        self.evaluate(&expression)
    }
}

/// Expression environment backed by runtime symbols.
struct RuntimeEnvironment<'a> {
    /// Runtime symbol source.
    runtime: &'a mut TaskRuntime,
}

impl ExpressionEnvironment for RuntimeEnvironment<'_> {
    fn resolve(&mut self, name: &str) -> Result<Option<Scalar>, ExpressionError> {
        Ok(self.runtime.symbol(name).cloned())
    }
}
