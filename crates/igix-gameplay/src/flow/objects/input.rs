//! Loaded `HumanPlayerInput` map-computer expression state.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::runtime::MissionFlowRuntime;
use crate::mission::GameplayTaskRecord;

use super::ObjectBehavior;
use super::init::{field_bool, field_expression, required_text};

/// Loaded `HumanPlayerInput` record and live map-computer task selector.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct HumanPlayerInputState {
    /// Authored `Record` flag.
    pub(in crate::flow) record: bool,

    /// Authored `Playback` flag.
    pub(in crate::flow) playback: bool,

    /// Authored input recording file path.
    pub(in crate::flow) file: String,

    /// Rounded value of `Mapcomputer on expression`, defaulting to one.
    pub(in crate::flow) map_computer_task: i32,
}

impl HumanPlayerInputState {
    /// Loads and validates required fields from one projected `HumanPlayerInput`.
    pub(in crate::flow) fn from_record(record: &GameplayTaskRecord) -> Result<Self, GameplayError> {
        let type_name = "HumanPlayerInput";
        let record_flag = field_bool(record, "Record")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Record"))?;
        let playback = field_bool(record, "Playback")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Playback"))?;
        let file = required_text(record, type_name, "File")?;

        if field_expression(record, "Mapcomputer on expression").is_none() {
            return Err(GameplayError::missing_field(
                record,
                type_name,
                "Mapcomputer on expression",
            ));
        }

        if record_flag || playback {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "HumanPlayerInput recording/playback is not supported by the gameplay host",
            ));
        }

        Ok(Self {
            record: record_flag,
            playback,
            file,
            map_computer_task: 1,
        })
    }
}

impl MissionFlowRuntime {
    /// Advances one `HumanPlayerInput` map-computer expression value.
    pub(in crate::flow) fn step_human_player_input(&mut self, index: usize) {
        let task = expression_number(&self.execution.tasks[index], "Mapcomputer on expression")
            .map(round_script_integer)
            .unwrap_or(1);

        if let ObjectBehavior::HumanPlayerInput { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            state.map_computer_task = task;
        }
    }
}

/// Reads one already-evaluated numeric expression from task state maps.
fn expression_number(task: &crate::flow::state::FlowTask, name: &str) -> Option<f64> {
    if let Some(value) = task.task_state.integers.get(name) {
        return Some(*value as f64);
    }

    if let Some(value) = task.task_state.reals.get(name) {
        return Some(*value);
    }

    task.task_state
        .flags
        .get(name)
        .map(|value| f64::from(u8::from(*value)))
}

/// Rounds a script expression value using the recovered round-to-even rule.
fn round_script_integer(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }

    value.round_ties_even() as i32
}
