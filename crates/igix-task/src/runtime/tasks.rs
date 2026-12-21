//! Task creation, destruction and hierarchy operations.

use crate::expression::Scalar;

use super::TaskRuntime;
use super::context::run_state_callback;
use super::state::TaskRecord;
use super::types::{TaskError, TaskId, TaskState, TaskTypeId};

impl TaskRuntime {
    /// Creates a task under an optional owner and optional non-negative script id.
    pub fn create_task(
        &mut self,
        type_id: TaskTypeId,
        owner: Option<TaskId>,
        script_id: Option<i32>,
        state: Box<dyn TaskState>,
    ) -> Result<TaskId, TaskError> {
        self.validate_new_task(type_id, owner, script_id)?;

        let id = TaskId {
            raw: self.next_task_id,
        };

        self.next_task_id += 1;
        self.tasks.push(Some(TaskRecord {
            id,
            type_id,
            script_id,
            owner,
            children: Vec::new(),
            alive: true,
            state: Some(state),
        }));

        self.link_new_task(id, owner, script_id);

        let result = self.run_create_callback(id);

        if let Err(error) = result {
            let _ = self.destroy_task(id);

            return Err(error);
        }

        Ok(id)
    }

    /// Validates type, owner and script-id uniqueness before allocation.
    fn validate_new_task(
        &self,
        type_id: TaskTypeId,
        owner: Option<TaskId>,
        script_id: Option<i32>,
    ) -> Result<(), TaskError> {
        if self.types.get(type_id.raw).is_none() {
            return Err(TaskError::UnknownTaskType { id: type_id });
        }

        if let Some(owner_id) = owner
            && !self.is_alive(owner_id)
        {
            return Err(TaskError::UnknownTask { id: owner_id });
        }

        if let Some(id) = script_id
            && id >= 0
            && self.script_ids.contains_key(&id)
        {
            return Err(TaskError::DuplicateScriptId { id });
        }

        Ok(())
    }

    /// Links a newly allocated task into the tree and script-id map.
    fn link_new_task(&mut self, id: TaskId, owner: Option<TaskId>, script_id: Option<i32>) {
        if let Some(owner_id) = owner {
            if let Some(parent) = self.task_mut(owner_id) {
                parent.children.push(id);
            }
        } else {
            self.roots.push(id);
        }

        if let Some(script_id) = script_id
            && script_id >= 0
        {
            self.script_ids.insert(script_id, id);
        }
    }

    /// Runs on_create on a newly inserted task state.
    fn run_create_callback(&mut self, id: TaskId) -> Result<(), TaskError> {
        run_state_callback(self, id, |state, context| state.on_create(context))
    }

    /// Destroys a task and its descendants in reverse creation order.
    pub fn destroy_task(&mut self, id: TaskId) -> Result<(), TaskError> {
        if !self.is_alive(id) {
            return Err(TaskError::UnknownTask { id });
        }

        self.destroy_children(id)?;
        self.run_destroy_callbacks(id)?;
        self.detach_task(id);

        Ok(())
    }

    /// Destroys direct children in reverse creation order.
    fn destroy_children(&mut self, id: TaskId) -> Result<(), TaskError> {
        let children = self
            .task(id)
            .map(|record| record.children.clone())
            .unwrap_or_default();

        for child in children.into_iter().rev() {
            if self.is_alive(child) {
                self.destroy_task(child)?;
            }
        }

        Ok(())
    }

    /// Runs pre-destroy and release callbacks on one task state.
    fn run_destroy_callbacks(&mut self, id: TaskId) -> Result<(), TaskError> {
        run_state_callback(self, id, |state, context| {
            state.on_pre_destroy(context)?;

            state.on_release(context)
        })
    }

    /// Marks a task destroyed, detaches it and removes its symbols and script id.
    fn detach_task(&mut self, id: TaskId) {
        let owner = self.task(id).and_then(|record| record.owner);
        let script_id = self.task(id).and_then(|record| record.script_id);

        if let Some(record) = self.task_mut(id) {
            record.alive = false;
            record.state = None;
        }

        self.remove_from_parent(id, owner);
        self.remove_script_id(id, script_id);
        self.symbols.retain(|_, entry| entry.owner != Some(id));

        let index = id.raw.saturating_sub(1) as usize;

        if index < self.tasks.len() {
            self.tasks[index] = None;
        }
    }

    /// Removes a destroyed child or root from its parent list.
    fn remove_from_parent(&mut self, id: TaskId, owner: Option<TaskId>) {
        if let Some(owner_id) = owner {
            if let Some(parent) = self.task_mut(owner_id) {
                parent.children.retain(|child| *child != id);
            }

            return;
        }

        self.roots.retain(|root| *root != id);
    }

    /// Removes a destroyed task's script-id entry when it still points to it.
    fn remove_script_id(&mut self, id: TaskId, script_id: Option<i32>) {
        let Some(script_id) = script_id else {
            return;
        };

        if self.script_ids.get(&script_id) == Some(&id) {
            self.script_ids.remove(&script_id);
        }
    }

    /// Sets a symbol owned by one task.
    pub(crate) fn set_task_symbol(&mut self, owner: TaskId, name: String, value: Scalar) {
        self.set_symbol(name, value, Some(owner));
    }
}
