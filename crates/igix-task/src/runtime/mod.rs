//! Deterministic typed task runtime core.

mod context;
mod events;
mod state;
mod tasks;
mod types;

use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};
use std::fmt;

use crate::expression::Scalar;

pub use context::TaskContext;
pub use types::{EventPayload, EventSlot, EventTarget, TaskError, TaskId, TaskState, TaskTypeId};

use state::{QueuedEvent, SymbolEntry, TaskRecord, TaskTypeDef};

/// Deterministic 30 Hz typed task runtime core.
pub struct TaskRuntime {
    /// Registered task type metadata indexed by type id.
    types: Vec<TaskTypeDef>,

    /// Registered type names keyed deterministically to their ids.
    type_by_name: BTreeMap<String, TaskTypeId>,

    /// Stable task slots indexed by id minus one; destroyed entries are empty.
    tasks: Vec<Option<TaskRecord>>,

    /// Non-negative script id lookup to live task ids.
    script_ids: HashMap<i32, TaskId>,

    /// Root task ids in creation order.
    roots: Vec<TaskId>,

    /// Current 30 Hz logic tick.
    tick: u64,

    /// Script-visible symbols and their optional owning tasks.
    symbols: BTreeMap<String, SymbolEntry>,

    /// Deterministic min-priority event queue.
    events: BinaryHeap<QueuedEvent>,

    /// Next event insertion sequence.
    next_sequence: u64,

    /// Next task instance id.
    next_task_id: u64,
}

impl fmt::Debug for TaskRuntime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TaskRuntime")
            .field("types", &self.types)
            .field("task_count", &self.live_task_count())
            .field("tick", &self.tick)
            .field("pending_events", &self.events.len())
            .finish()
    }
}

impl Default for TaskRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskRuntime {
    /// Creates an empty task runtime with no registered task types.
    #[must_use]
    pub fn new() -> Self {
        Self {
            types: Vec::new(),
            type_by_name: BTreeMap::new(),
            tasks: Vec::new(),
            script_ids: HashMap::new(),
            roots: Vec::new(),
            tick: 0,
            symbols: BTreeMap::new(),
            events: BinaryHeap::new(),
            next_sequence: 0,
            next_task_id: 1,
        }
    }

    /// Registers a task type with an optional base type.
    pub fn register_type(
        &mut self,
        name: impl Into<String>,
        base: Option<TaskTypeId>,
    ) -> Result<TaskTypeId, TaskError> {
        let name = name.into();

        if self.type_by_name.contains_key(&name) {
            return Err(TaskError::DuplicateTaskType { name });
        }

        if let Some(base_id) = base
            && self.types.get(base_id.raw).is_none()
        {
            return Err(TaskError::UnknownBaseType { id: base_id });
        }

        let id = TaskTypeId {
            raw: self.types.len(),
        };

        self.types.push(TaskTypeDef {
            name: name.clone(),
            base,
            event_slots: BTreeSet::new(),
        });
        self.type_by_name.insert(name, id);

        Ok(id)
    }

    /// Subscribes a task type to an event slot.
    pub fn subscribe(&mut self, type_id: TaskTypeId, slot: EventSlot) -> Result<(), TaskError> {
        let definition = self
            .types
            .get_mut(type_id.raw)
            .ok_or(TaskError::UnknownTaskType { id: type_id })?;

        definition.event_slots.insert(slot);

        Ok(())
    }

    /// Returns whether a task type (including its base chain) subscribes to a slot.
    #[must_use]
    pub fn type_accepts_event(&self, type_id: TaskTypeId, slot: EventSlot) -> bool {
        let mut current = Some(type_id);

        while let Some(id) = current {
            let Some(definition) = self.types.get(id.raw) else {
                return false;
            };

            if definition.event_slots.contains(&slot) {
                return true;
            }

            current = definition.base;
        }

        false
    }

    /// Reports whether one type derives from another type.
    #[must_use]
    pub fn is_derived_from(&self, type_id: TaskTypeId, base: TaskTypeId) -> bool {
        let mut current = Some(type_id);

        while let Some(id) = current {
            if id == base {
                return true;
            }

            current = self
                .types
                .get(id.raw)
                .and_then(|definition| definition.base);
        }

        false
    }

    /// Returns the registered name for one task type.
    #[must_use]
    pub fn type_name(&self, type_id: TaskTypeId) -> Option<&str> {
        self.types
            .get(type_id.raw)
            .map(|definition| definition.name.as_str())
    }

    /// Returns whether a task exists and is alive.
    #[must_use]
    pub fn is_alive(&self, id: TaskId) -> bool {
        self.task(id).is_some_and(|record| record.alive)
    }

    /// Returns the number of live tasks.
    #[must_use]
    pub fn live_task_count(&self) -> usize {
        self.tasks
            .iter()
            .flatten()
            .filter(|record| record.alive)
            .count()
    }

    /// Returns the current 30 Hz runtime tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Returns the task id registered for a non-negative script id.
    #[must_use]
    pub fn task_by_script_id(&self, script_id: i32) -> Option<TaskId> {
        self.script_ids
            .get(&script_id)
            .copied()
            .filter(|id| self.is_alive(*id))
    }

    /// Returns a task's owner when it has one.
    #[must_use]
    pub fn owner(&self, id: TaskId) -> Option<TaskId> {
        self.task(id).and_then(|record| record.owner)
    }

    /// Returns direct children in creation order.
    #[must_use]
    pub fn children(&self, id: TaskId) -> &[TaskId] {
        self.task(id)
            .map(|record| record.children.as_slice())
            .unwrap_or(&[])
    }

    /// Returns root tasks in creation order.
    #[must_use]
    pub fn roots(&self) -> &[TaskId] {
        &self.roots
    }

    /// Returns a task's type id.
    #[must_use]
    pub fn task_type(&self, id: TaskId) -> Option<TaskTypeId> {
        self.task(id).map(|record| record.type_id)
    }

    /// Sets a symbol with an optional owning task.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Scalar, owner: Option<TaskId>) {
        self.symbols
            .insert(name.into(), SymbolEntry { owner, value });
    }

    /// Reads a script-visible symbol.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<&Scalar> {
        self.symbols.get(name).map(|entry| &entry.value)
    }

    /// Returns a live task record by stable identifier.
    pub(crate) fn task(&self, id: TaskId) -> Option<&TaskRecord> {
        let index = id.raw.checked_sub(1)? as usize;

        self.tasks.get(index).and_then(Option::as_ref)
    }

    /// Returns a mutable live task record by stable identifier.
    pub(crate) fn task_mut(&mut self, id: TaskId) -> Option<&mut TaskRecord> {
        let index = id.raw.checked_sub(1)? as usize;

        self.tasks.get_mut(index).and_then(Option::as_mut)
    }
}
