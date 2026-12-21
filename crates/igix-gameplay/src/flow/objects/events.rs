//! Gameplay and subsystem events applied to object task state.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::task_state;

use crate::flow::runtime::MissionFlowRuntime;

use super::state::InteractableKind;

impl MissionFlowRuntime {
    /// Applies one completed player interaction to the matching task state.
    pub fn apply_interaction(
        &mut self,
        task_id: i32,
        prompt_key: &str,
    ) -> Result<(), GameplayError> {
        let _ = prompt_key;

        let Some((index, kind)) =
            self.execution
                .tasks
                .iter()
                .enumerate()
                .find_map(|(index, task)| {
                    if task.task_state.task_id != task_id {
                        return None;
                    }

                    InteractableKind::from_task_type(task.task_state.task_type)
                        .map(|kind| (index, kind))
                })
        else {
            return Ok(());
        };

        match kind {
            InteractableKind::Door => self.interact_door(index),
            InteractableKind::Switch => self.interact_switch(index),
            InteractableKind::Terminal => self.interact_terminal(index),
            InteractableKind::Pickup => {
                self.execution.tasks[index].set_flag("isPickedUp", true);
            }
            InteractableKind::Cabinet => {
                self.execution.tasks[index].set_flag("isSearched", true);
            }
            InteractableKind::GenericTba => self.interact_generic_tba(index),
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Picks a door lock or toggles its open request.
    fn interact_door(&mut self, index: usize) {
        if self.task_flag(index, "isLocked") {
            if self.task_flag(index, "Pickable") {
                self.execution.tasks[index].set_flag("isPicked", true);
                self.execution.tasks[index].set_flag("isLocked", false);
            }

            return;
        }

        self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested = !self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested;
    }

    /// Starts a switch press pulse with a two-tick settle window.
    fn interact_switch(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isPressed", true);
        self.execution.tasks[index]
            .object
            .object_core
            .switch_pressed_at = Some(self.execution.tick);
    }

    /// Activates a terminal hack when it is powered and intact.
    fn interact_terminal(&mut self, index: usize) {
        let usable = self.task_flag(index, "isOn")
            && !self.task_flag(index, "isExploded")
            && !self.task_flag(index, "isHacked");

        if usable {
            self.execution.tasks[index].set_flag("isHacked", true);
            self.execution.tasks[index].set_flag("isHackedThisTick", true);
            self.execution.tasks[index]
                .object
                .object_core
                .terminal_hacked_at = Some(self.execution.tick);
        }
    }

    /// Latches a generic TBA use and completion pulse.
    fn interact_generic_tba(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isInUse", true);
        self.execution.tasks[index].set_flag("isFinished", true);
        self.execution.tasks[index].set_flag("isFinishedThisTick", true);
        self.execution.tasks[index].object.object_tba.tba_in_use_at = Some(self.execution.tick);
        self.execution.tasks[index]
            .object
            .object_tba
            .tba_finished_at = Some(self.execution.tick);
    }

    /// Updates one schema-validated boolean task-state field from a subsystem.
    pub fn set_task_flag(
        &mut self,
        type_name: &str,
        task_id: i32,
        field: &str,
        value: bool,
    ) -> Result<(), GameplayError> {
        let index = self.state_task_index(type_name, task_id, field)?;

        self.apply_task_flag(index, field, value)
    }

    /// Updates one schema-validated boolean task-state field by raw task index.
    pub fn set_task_flag_by_raw_index(
        &mut self,
        raw_task_index: usize,
        field: &str,
        value: bool,
    ) -> Result<(), GameplayError> {
        let Some(index) = self
            .execution
            .tasks
            .iter()
            .position(|task| task.task_state.raw_task_index == raw_task_index)
        else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                "mission_task",
                format!("raw task index {raw_task_index} was not loaded as a flow task"),
            ));
        };

        self.apply_task_flag(index, field, value)
    }

    /// Writes one validated boolean flag and synchronizes its script symbols.
    fn apply_task_flag(
        &mut self,
        index: usize,
        field: &str,
        value: bool,
    ) -> Result<(), GameplayError> {
        let type_name = self.execution.tasks[index].task_state.type_name.clone();

        validate_state_field(&type_name, field)?;
        self.execution.tasks[index].set_flag(field, value);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Reads one boolean task-state field by raw task index.
    #[must_use]
    pub fn task_flag_by_raw_index(&self, raw_task_index: usize, field: &str) -> Option<bool> {
        self.execution
            .tasks
            .iter()
            .find(|task| task.task_state.raw_task_index == raw_task_index)
            .and_then(|task| task.task_state.flags.get(field).copied())
    }

    /// Updates one schema-validated integer task-state field from a subsystem.
    pub fn set_task_integer(
        &mut self,
        type_name: &str,
        task_id: i32,
        field: &str,
        value: i64,
    ) -> Result<(), GameplayError> {
        let index = self.state_task_index(type_name, task_id, field)?;

        self.execution.tasks[index].set_integer(field, value);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Resolves one task and validates its field against the state schema.
    fn state_task_index(
        &self,
        type_name: &str,
        task_id: i32,
        field: &str,
    ) -> Result<usize, GameplayError> {
        let index = self.task_index(type_name, task_id)?;

        validate_state_field(type_name, field)?;

        Ok(index)
    }

    /// Finds one task instance by type name and raw task id.
    fn task_index(&self, type_name: &str, task_id: i32) -> Result<usize, GameplayError> {
        self.execution
            .tasks
            .iter()
            .position(|task| {
                task.task_state.type_name == type_name && task.task_state.task_id == task_id
            })
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::UnknownDefinition,
                    type_name,
                    format!("task {type_name}_{task_id} was not loaded"),
                )
            })
    }
}

/// Validates that one field belongs to the task type's native state schema.
fn validate_state_field(type_name: &str, field: &str) -> Result<(), GameplayError> {
    let valid = task_state::task_state_fields_by_name(type_name)
        .is_some_and(|fields| fields.contains(&field));

    if valid {
        return Ok(());
    }

    Err(GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        type_name,
        format!("task type {type_name} has no state field '{field}'"),
    ))
}
