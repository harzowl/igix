//! Gameplay and subsystem events applied to object task state.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::task_state;

use crate::flow::runtime::MissionFlowRuntime;

use super::state::is_interactable;

impl MissionFlowRuntime {
    /// Applies one completed player interaction to the matching task state.
    pub fn apply_interaction(
        &mut self,
        task_id: i32,
        prompt_key: &str,
    ) -> Result<(), GameplayError> {
        let _ = prompt_key;

        let Some(index) = self
            .tasks
            .iter()
            .position(|task| task.task_id == task_id && is_interactable(&task.type_name))
        else {
            return Ok(());
        };
        let type_name = self.tasks[index].type_name.clone();

        match type_name.as_str() {
            "Door" => self.interact_door(index),
            "Switch" => self.interact_switch(index),
            "Terminal" => self.interact_terminal(index),
            "GenericPickup" | "GunPickup" | "AmmoPickup" => {
                self.tasks[index]
                    .flags
                    .insert("isPickedUp".to_owned(), true);
            }
            "Cabinet" => {
                self.tasks[index]
                    .flags
                    .insert("isSearched".to_owned(), true);
            }
            "GenericTBA" | "PlaceExplosiveTBA" => self.interact_generic_tba(index),
            _ => {}
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Picks a door lock or toggles its open request.
    fn interact_door(&mut self, index: usize) {
        if self.task_flag(index, "isLocked") {
            if self.task_flag(index, "Pickable") {
                self.tasks[index].flags.insert("isPicked".to_owned(), true);
                self.tasks[index].flags.insert("isLocked".to_owned(), false);
            }

            return;
        }

        self.tasks[index].object.door_open_requested =
            !self.tasks[index].object.door_open_requested;
    }

    /// Starts a switch press pulse with a two-tick settle window.
    fn interact_switch(&mut self, index: usize) {
        self.tasks[index].flags.insert("isPressed".to_owned(), true);
        self.tasks[index].object.switch_pressed_at = Some(self.tick);
    }

    /// Activates a terminal hack when it is powered and intact.
    fn interact_terminal(&mut self, index: usize) {
        let usable = self.task_flag(index, "isOn")
            && !self.task_flag(index, "isExploded")
            && !self.task_flag(index, "isHacked");

        if usable {
            self.tasks[index].flags.insert("isHacked".to_owned(), true);
            self.tasks[index]
                .flags
                .insert("isHackedThisTick".to_owned(), true);
            self.tasks[index].object.terminal_hacked_at = Some(self.tick);
        }
    }

    /// Latches a generic TBA use and completion pulse.
    fn interact_generic_tba(&mut self, index: usize) {
        self.tasks[index].flags.insert("isInUse".to_owned(), true);
        self.tasks[index]
            .flags
            .insert("isFinished".to_owned(), true);
        self.tasks[index]
            .flags
            .insert("isFinishedThisTick".to_owned(), true);
        self.tasks[index].object.tba_in_use_at = Some(self.tick);
        self.tasks[index].object.tba_finished_at = Some(self.tick);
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
            .tasks
            .iter()
            .position(|task| task.raw_task_index == raw_task_index)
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
        let type_name = self.tasks[index].type_name.clone();

        validate_state_field(&type_name, field)?;
        self.tasks[index].flags.insert(field.to_owned(), value);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Reads one boolean task-state field by raw task index.
    #[must_use]
    pub fn task_flag_by_raw_index(&self, raw_task_index: usize, field: &str) -> Option<bool> {
        self.tasks
            .iter()
            .find(|task| task.raw_task_index == raw_task_index)
            .and_then(|task| task.flags.get(field).copied())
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

        self.tasks[index].integers.insert(field.to_owned(), value);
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
        self.tasks
            .iter()
            .position(|task| task.type_name == type_name && task.task_id == task_id)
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
    let valid =
        task_state::task_state_fields(type_name).is_some_and(|fields| fields.contains(&field));

    if valid {
        return Ok(());
    }

    Err(GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        type_name,
        format!("task type {type_name} has no state field '{field}'"),
    ))
}
