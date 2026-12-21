//! Runtime identifiers, errors, event payloads and behavior trait.

use std::fmt;

use crate::expression::{ExpressionError, Scalar};

/// Stable task type identifier allocated by a [`TaskRuntime`](super::TaskRuntime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskTypeId {
    /// Zero-based task type registry index.
    pub raw: usize,
}

/// Stable task instance identifier allocated by a [`TaskRuntime`](super::TaskRuntime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskId {
    /// One-based stable task instance identifier.
    pub raw: u64,
}

/// Shared event slot identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventSlot {
    /// Shared event channel number.
    pub raw: u16,
}

/// Task runtime failure category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    /// A task type name was already registered.
    DuplicateTaskType {
        /// Duplicated type name.
        name: String,
    },

    /// A base task type does not exist.
    UnknownBaseType {
        /// Missing base type id.
        id: TaskTypeId,
    },

    /// A task type identifier does not exist.
    UnknownTaskType {
        /// Missing task type id.
        id: TaskTypeId,
    },

    /// A task identifier does not exist or was destroyed.
    UnknownTask {
        /// Missing task id.
        id: TaskId,
    },

    /// A non-negative script id was already registered.
    DuplicateScriptId {
        /// Duplicated script id.
        id: i32,
    },

    /// A task handler failed with a diagnostic.
    Handler {
        /// Human-readable handler failure.
        message: String,
    },

    /// Task-expression failure.
    Expression {
        /// Underlying expression failure.
        error: ExpressionError,
    },
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateTaskType { name } => write!(formatter, "duplicate task type '{name}'"),
            Self::UnknownBaseType { id } => write!(formatter, "unknown base task type {:?}", id),
            Self::UnknownTaskType { id } => write!(formatter, "unknown task type {:?}", id),
            Self::UnknownTask { id } => write!(formatter, "unknown task {:?}", id),
            Self::DuplicateScriptId { id } => write!(formatter, "duplicate task script id {id}"),
            Self::Handler { message } => formatter.write_str(message),
            Self::Expression { error } => write!(formatter, "expression error: {error}"),
        }
    }
}

impl std::error::Error for TaskError {}

impl From<ExpressionError> for TaskError {
    fn from(error: ExpressionError) -> Self {
        Self::Expression { error }
    }
}

/// Event payload carried through task dispatch.
#[derive(Debug, Clone, PartialEq)]
pub enum EventPayload {
    /// No payload.
    None,

    /// Single scalar value.
    Scalar {
        /// Carried scalar payload.
        value: Scalar,
    },

    /// Named event with optional scalar.
    Named {
        /// Event name.
        name: String,

        /// Optional scalar payload.
        value: Option<Scalar>,
    },

    /// Raw integer payload.
    Int {
        /// Carried integer payload.
        value: i64,
    },
}

impl EventPayload {
    /// Returns a scalar snapshot for scalar or integer payloads.
    #[must_use]
    pub fn scalar_value(&self) -> Option<Scalar> {
        match self {
            Self::Scalar { value } => Some(value.clone()),
            Self::Named { value, .. } => value.clone(),
            Self::Int { value } => Some(Scalar::Int { value: *value }),
            Self::None => None,
        }
    }
}

/// Destination of one queued event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventTarget {
    /// Deliver to one task.
    Task {
        /// Target task id.
        id: TaskId,
    },

    /// Deliver to all direct children of a task.
    Children {
        /// Parent task id.
        id: TaskId,
    },

    /// Deliver recursively to a task and its descendants.
    Subtree {
        /// Subtree root task id.
        id: TaskId,
    },
}

/// Default success result for optional task behavior callbacks.
fn task_hook_ok() -> Result<(), TaskError> {
    Ok(())
}

/// One task behavior implementation.
pub trait TaskState: fmt::Debug {
    /// Called after the task is inserted into the runtime.
    fn on_create(
        &mut self,
        _create_context: &mut crate::runtime::TaskContext<'_>,
    ) -> Result<(), TaskError> {
        task_hook_ok()
    }

    /// Called once per 30 Hz logic update.
    fn on_update(
        &mut self,
        _update_context: &mut crate::runtime::TaskContext<'_>,
    ) -> Result<(), TaskError> {
        task_hook_ok()
    }

    /// Handles one event dispatched to this task.
    fn on_event(
        &mut self,
        _context: &mut crate::runtime::TaskContext<'_>,
        _slot: EventSlot,
        _payload: &mut EventPayload,
    ) -> Result<(), TaskError> {
        task_hook_ok()
    }

    /// Called before the task is destroyed.
    fn on_pre_destroy(
        &mut self,
        _destroy_context: &mut crate::runtime::TaskContext<'_>,
    ) -> Result<(), TaskError> {
        task_hook_ok()
    }

    /// Called after children are destroyed but while the task node still exists.
    fn on_release(
        &mut self,
        _release_context: &mut crate::runtime::TaskContext<'_>,
    ) -> Result<(), TaskError> {
        task_hook_ok()
    }
}
