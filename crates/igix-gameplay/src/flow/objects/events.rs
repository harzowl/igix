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
            InteractableKind::Door => self.interact_door(index)?,
            InteractableKind::Switch => self.interact_switch(index),
            InteractableKind::Terminal => self.interact_terminal(index)?,
            InteractableKind::Pickup => {
                self.execution.tasks[index].set_flag("isPickedUp", true);
            }
            InteractableKind::Cabinet => self.interact_cabinet(index)?,
            InteractableKind::GenericTba => self.interact_generic_tba(index)?,
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Picks a door lock over its authored duration or toggles its open request.
    fn interact_door(&mut self, index: usize) -> Result<(), GameplayError> {
        if self.task_flag(index, "isLocked") {
            let picking = self.execution.tasks[index]
                .object
                .object_door
                .pick_remaining_ticks
                .is_some();

            if self.task_flag(index, "Pickable") && !picking {
                let ticks = self.object_field_ticks(index, "Door", "Pick lock time (s)")?;

                if ticks <= 0.0 {
                    self.complete_door_pick(index);
                } else {
                    self.execution.tasks[index]
                        .object
                        .object_door
                        .pick_remaining_ticks = Some(ticks);
                }
            }

            return Ok(());
        }

        self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested = !self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested;

        Ok(())
    }

    /// Completes a door lock pick and updates its lock/picked flags.
    pub(in crate::flow) fn complete_door_pick(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isPicked", true);
        self.execution.tasks[index].set_flag("isLocked", false);
        self.execution.tasks[index]
            .object
            .object_door
            .pick_remaining_ticks = None;
    }

    /// Starts a switch press pulse with a two-tick settle window.
    fn interact_switch(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isPressed", true);
        self.execution.tasks[index]
            .object
            .object_core
            .switch_pressed_at = Some(self.execution.tick);
    }

    /// Starts or immediately completes a terminal hack over its authored duration.
    fn interact_terminal(&mut self, index: usize) -> Result<(), GameplayError> {
        let in_progress = self.execution.tasks[index]
            .object
            .object_core
            .hack_remaining_ticks
            .is_some();
        let usable = self.task_flag(index, "isOn")
            && !self.task_flag(index, "isExploded")
            && !self.task_flag(index, "isHacked")
            && !in_progress;

        if usable {
            let type_name = self.execution.tasks[index].task_state.type_name.clone();
            let ticks = self.object_field_ticks(index, &type_name, "Hack Time (s)")?;

            if ticks <= 0.0 {
                self.complete_terminal_hack(index);
            } else {
                self.execution.tasks[index]
                    .object
                    .object_core
                    .hack_remaining_ticks = Some(ticks);
            }
        }

        Ok(())
    }

    /// Completes an in-progress terminal hack and its two-tick pulse.
    pub(in crate::flow) fn complete_terminal_hack(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isHacked", true);
        self.execution.tasks[index].set_flag("isHackedThisTick", true);
        self.execution.tasks[index]
            .object
            .object_core
            .terminal_hacked_at = Some(self.execution.tick);
        self.execution.tasks[index]
            .object
            .object_core
            .hack_remaining_ticks = None;
    }

    /// Starts or immediately completes a cabinet search over its authored duration.
    fn interact_cabinet(&mut self, index: usize) -> Result<(), GameplayError> {
        if self.task_flag(index, "isSearched")
            || self.execution.tasks[index]
                .object
                .object_core
                .search_remaining_ticks
                .is_some()
        {
            return Ok(());
        }

        let ticks = self.object_field_ticks(index, "Cabinet", "Search Time (s)")?;

        if ticks <= 0.0 {
            self.complete_cabinet_search(index);
        } else {
            self.execution.tasks[index].set_flag("isInUse", true);
            self.execution.tasks[index]
                .object
                .object_core
                .search_remaining_ticks = Some(ticks);
        }

        Ok(())
    }

    /// Completes a cabinet search and publishes its searched state.
    pub(in crate::flow) fn complete_cabinet_search(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isSearched", true);
        self.execution.tasks[index].set_flag("isInUse", false);
        self.execution.tasks[index]
            .object
            .object_core
            .search_remaining_ticks = None;
    }

    /// Starts or immediately completes a generic TBA use over its authored duration.
    fn interact_generic_tba(&mut self, index: usize) -> Result<(), GameplayError> {
        if self.execution.tasks[index]
            .object
            .object_tba
            .activation_remaining_ticks
            .is_some()
        {
            return Ok(());
        }

        let type_name = self.execution.tasks[index].task_state.type_name.clone();
        let ticks = self.object_field_ticks(index, &type_name, "Activate Time (s)")?;

        self.execution.tasks[index].set_flag("isInUse", true);
        self.execution.tasks[index].object.object_tba.tba_in_use_at = Some(self.execution.tick);

        if ticks <= 0.0 {
            self.complete_generic_tba(index);
        } else {
            self.execution.tasks[index]
                .object
                .object_tba
                .activation_remaining_ticks = Some(ticks);
        }

        Ok(())
    }

    /// Completes a generic TBA activation and its two-tick pulse.
    pub(in crate::flow) fn complete_generic_tba(&mut self, index: usize) {
        self.execution.tasks[index].set_flag("isFinished", true);
        self.execution.tasks[index].set_flag("isFinishedThisTick", true);
        self.execution.tasks[index]
            .object
            .object_tba
            .tba_finished_at = Some(self.execution.tick);
        self.execution.tasks[index]
            .object
            .object_tba
            .activation_remaining_ticks = None;
    }

    /// Reads one required non-negative authored duration field as 30 Hz ticks.
    fn object_field_ticks(
        &self,
        index: usize,
        type_name: &str,
        field: &str,
    ) -> Result<f64, GameplayError> {
        let task = &self.execution.tasks[index];
        let seconds = task.task_state.reals.get(field).copied().ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &task.task_state.script_name,
                format!("{type_name} task is missing its {field} field"),
            )
        })?;

        if !seconds.is_finite() || seconds < 0.0 {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &task.task_state.script_name,
                format!("{type_name} {field} must be non-negative, found {seconds}"),
            ));
        }

        Ok((seconds * 30.0).round())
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

        if (type_name == "Switch" || type_name == "RotatingObject")
            && field == "isDestroyed"
            && value
            && !self.task_flag(index, "Destructable")
        {
            return Ok(());
        }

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
