//! Internal task registry, records, symbols and queued event storage.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::expression::Scalar;

use super::types::{EventPayload, EventSlot, EventTarget, TaskId, TaskState, TaskTypeId};

/// Registered task type metadata and inherited symbol subscriptions.
#[derive(Debug, Clone)]
pub(crate) struct TaskTypeDef {
    /// Registered type name.
    pub(crate) name: String,

    /// Optional base type for inheritance checks.
    pub(crate) base: Option<TaskTypeId>,

    /// Event slots subscribed directly on this type.
    pub(crate) event_slots: BTreeSet<EventSlot>,
}

/// One live or destroyed task record.
pub(crate) struct TaskRecord {
    /// Stable task instance id.
    pub(crate) id: TaskId,

    /// Registered task type id.
    pub(crate) type_id: TaskTypeId,

    /// Optional non-negative script id.
    pub(crate) script_id: Option<i32>,

    /// Optional owning parent task.
    pub(crate) owner: Option<TaskId>,

    /// Direct children in creation order.
    pub(crate) children: Vec<TaskId>,

    /// Whether the task is still live.
    pub(crate) alive: bool,

    /// Boxed behavior state, temporarily removed during callback dispatch.
    pub(crate) state: Option<Box<dyn TaskState>>,
}

impl std::fmt::Debug for TaskRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TaskRecord")
            .field("id", &self.id)
            .field("type_id", &self.type_id)
            .field("script_id", &self.script_id)
            .field("owner", &self.owner)
            .field("children", &self.children)
            .field("alive", &self.alive)
            .finish_non_exhaustive()
    }
}

/// One script-visible symbol value and optional owning task.
#[derive(Debug, Clone)]
pub(crate) struct SymbolEntry {
    /// Task that owns and cleans up this symbol when destroyed.
    pub(crate) owner: Option<TaskId>,

    /// Current symbol scalar value.
    pub(crate) value: Scalar,
}

/// Scheduled event in the deterministic priority queue.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QueuedEvent {
    /// Runtime tick when this event becomes due.
    pub(crate) due_tick: u64,

    /// Lower priority values run first at the same tick.
    pub(crate) priority: i32,

    /// Monotonic insertion sequence for deterministic ties.
    pub(crate) sequence: u64,

    /// Event destination scope.
    pub(crate) target: EventTarget,

    /// Shared event slot subscribed by task types.
    pub(crate) slot: EventSlot,

    /// Immutable event payload cloned for multi-target delivery.
    pub(crate) payload: EventPayload,
}

impl Eq for QueuedEvent {}

impl PartialOrd for QueuedEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for QueuedEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .due_tick
            .cmp(&self.due_tick)
            .then_with(|| other.priority.cmp(&self.priority))
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}
