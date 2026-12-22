//! Script-driven `AnimTask` keyframe streams and linked target parameters.

use super::init::{field_expression, field_int};
use super::state::ObjectBehavior;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::state::ticks_from_seconds;
use crate::flow::types::{AnimTaskDispatch, AnimTaskDrive};
use crate::mission::GameplayTaskRecord;
use crate::value::DataValue;
use igix_mission::TaskType;

/// Number of float parameter slots owned by one `AnimTask` block.
const ANIM_PARAMETER_SLOTS: usize = 32;

/// Keyframe parameter code that stores the inter-keyframe delay.
const ANIM_DELAY_CODE: u8 = 0x20;

/// One decoded `(parameter code, float value)` `AnimData` keyframe entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct AnimTaskKeyframe {
    /// Target parameter slot or delay code.
    code: u8,

    /// Authored numeric value.
    value: f32,
}

/// Runtime stream state for one loaded `AnimTask`.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct AnimTaskState {
    /// Linked target task id, or `-1` when unlinked.
    target_task_id: i32,

    /// Raw task index of the linked target task, when present.
    target_raw_task_index: Option<usize>,

    /// Decoded keyframe stream in authored order.
    keyframes: Vec<AnimTaskKeyframe>,

    /// Current 32-slot parameter block published by the stream.
    parameters: Vec<f32>,

    /// Current keyframe cursor in keyframes.
    keyframe_time: f32,

    /// Remaining tick delay before advancing to the next keyframe.
    keyframe_delay: f32,

    /// Ordered dispatches emitted during the latest frame advance.
    frame_dispatches: Vec<AnimTaskDispatch>,

    /// Linked target task family used by reset dispatch mutations.
    target_task_type: Option<TaskType>,

    /// Number of target-handler dispatches already processed.
    processed_dispatches: u64,

    /// Count supplied to the latest target-handler dispatch.
    last_dispatch_count: u64,

    /// Whether the task was running on the previous flow step.
    was_running: bool,
}

impl AnimTaskState {
    /// Parses one projected `AnimTask` record and its `AnimData` stream.
    pub(in crate::flow) fn from_record(record: &GameplayTaskRecord) -> Result<Self, GameplayError> {
        if field_expression(record, "Run").is_none() {
            return Err(GameplayError::missing_field(record, "AnimTask", "Run"));
        }

        let target_task_id = field_int(record, "TargetID")
            .ok_or_else(|| GameplayError::missing_field(record, "AnimTask", "TargetID"))?;
        let keyframes = parse_anim_data(record)?;

        Ok(Self {
            target_task_id,
            target_raw_task_index: None,
            keyframes,
            parameters: vec![0.0; ANIM_PARAMETER_SLOTS],
            keyframe_time: 0.0,
            keyframe_delay: 0.0,
            frame_dispatches: Vec::new(),
            target_task_type: None,
            processed_dispatches: 0,
            last_dispatch_count: 0,
            was_running: false,
        })
    }

    /// Binds the linked target task id to its raw mission task index.
    pub(in crate::flow) fn bind_target(
        &mut self,
        raw_task_index: usize,
        task_type: Option<TaskType>,
    ) {
        self.target_raw_task_index = Some(raw_task_index);
        self.target_task_type = task_type;
    }

    /// Performs the initial script-write `SetStep(0)` reset and dispatch.
    pub(in crate::flow) fn script_write(&mut self) {
        self.parameters.fill(0.0);
        self.keyframe_time = 0.0;
        self.keyframe_delay = 0.0;
        self.frame_dispatches.clear();
        self.processed_dispatches = 0;
        self.last_dispatch_count = 0;
        self.was_running = false;
        self.advance_keyframe();
        self.apply_target_reset();
    }

    /// Applies retail reset-handler mutations to the shared parameter block.
    fn apply_target_reset(&mut self) {
        match self.target_task_type {
            Some(TaskType::Heli) => {
                set_parameter(&mut self.parameters, 0, 0.0);
                set_parameter(&mut self.parameters, 1, 0.0);
                set_parameter(&mut self.parameters, 2, 0.0);
                set_parameter(&mut self.parameters, 3, -1.0);
                set_parameter(&mut self.parameters, 4, -2.0);
            }
            Some(TaskType::Car) => {
                set_parameter(&mut self.parameters, 1, -1.0);
                set_parameter(&mut self.parameters, 2, -2.0);
            }
            Some(TaskType::Train) => {
                set_parameter(&mut self.parameters, 1, -2.0);
            }
            _ => {}
        }
    }

    /// Advances the stream by one 30 Hz task update.
    fn advance_keyframe(&mut self) {
        let index = self.keyframe_time.round() as usize;

        if index >= self.keyframes.len() {
            return;
        }

        if self.keyframe_delay != 0.0 {
            self.keyframe_delay -= 1.0;

            if self.keyframe_delay == 0.0 {
                self.keyframe_time += 1.0;
            }
        }

        if self.keyframe_delay != 0.0 {
            return;
        }

        loop {
            let next = self.keyframe_time.round() as usize;
            let Some(entry) = self.keyframes.get(next).copied() else {
                break;
            };
            let value = if entry.code == ANIM_DELAY_CODE {
                entry.value.round()
            } else {
                entry.value
            };

            if entry.code == ANIM_DELAY_CODE {
                self.keyframe_delay = value;
            } else if let Some(slot) = self.parameters.get_mut(usize::from(entry.code)) {
                *slot = value;
            }

            if self.keyframe_delay != 0.0 {
                break;
            }

            self.keyframe_time += 1.0;
        }
    }

    /// Marks the stream inactive so the next running phase aligns to global ticks.
    pub(in crate::flow) fn stop(&mut self) {
        self.was_running = false;
    }

    /// Clears dispatches recorded during the previous frame advance.
    pub(in crate::flow) fn clear_frame_dispatches(&mut self) {
        self.frame_dispatches.clear();
    }

    /// Stops a stream gated by a disabled ancestor conditional container.
    pub(in crate::flow) fn gate_disabled(&mut self) {
        self.frame_dispatches.clear();
        self.stop();
    }

    /// Advances the stream over the global 30 Hz ticks crossed this frame.
    fn advance(&mut self, ticks: u64) -> u64 {
        self.was_running = true;

        for _ in 0..ticks {
            self.advance_keyframe();

            let dispatch_count = self.processed_dispatches;

            if dispatch_count == 0 {
                self.apply_target_reset();
            }

            self.processed_dispatches = self.processed_dispatches.saturating_add(1);
            self.last_dispatch_count = dispatch_count;
            self.frame_dispatches.push(AnimTaskDispatch {
                dispatch_count,
                parameters: self.parameters.clone(),
            });
        }

        ticks
    }

    /// Returns a copied snapshot of the current parameter block.
    fn parameter_snapshot(&self) -> Vec<f32> {
        self.parameters.clone()
    }

    /// Returns the linked target task id.
    fn target_task_id(&self) -> i32 {
        self.target_task_id
    }

    /// Returns the linked target raw mission index.
    fn target_raw_task_index(&self) -> Option<usize> {
        self.target_raw_task_index
    }

    /// Returns the dispatch count supplied to the latest target update.
    fn last_dispatch_count(&self) -> u64 {
        self.last_dispatch_count
    }
}

/// Writes one shared parameter slot when within the published block.
fn set_parameter(parameters: &mut [f32], slot: usize, value: f32) {
    if let Some(parameter) = parameters.get_mut(slot) {
        *parameter = value;
    }
}

/// Parses the variable-width `AnimData` count and keyframe pairs from a task record.
fn parse_anim_data(record: &GameplayTaskRecord) -> Result<Vec<AnimTaskKeyframe>, GameplayError> {
    let Some(field) = record.field("AnimData") else {
        return Ok(Vec::new());
    };
    let projected_count = field.raw_values.first().cloned();
    let implicit_count = match &field.value {
        crate::mission::GameplayFieldValue::Raw { value } => Some(value.clone()),
        _ => None,
    };
    let count_value = projected_count.or(implicit_count);
    let skip = usize::from(!field.raw_values.is_empty());
    let mut values = field
        .raw_values
        .iter()
        .skip(skip)
        .chain(record.trailing.iter())
        .filter(|value| !matches!(value, DataValue::Unit));
    let count = count_value
        .and_then(|value| value.as_i32())
        .filter(|count| *count >= 0)
        .ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "AnimTask AnimData has a missing or negative keyframe count",
            )
        })? as usize;
    let mut keyframes = Vec::with_capacity(count);

    for _ in 0..count {
        keyframes.push(parse_anim_keyframe(record, &mut values)?);
    }

    Ok(keyframes)
}

/// Reads one parameter code and finite float value from an `AnimData` stream.
fn parse_anim_keyframe<'a>(
    record: &GameplayTaskRecord,
    values: &mut impl Iterator<Item = &'a DataValue>,
) -> Result<AnimTaskKeyframe, GameplayError> {
    let code = values
        .next()
        .and_then(DataValue::as_i32)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "AnimTask AnimData has an invalid parameter code",
            )
        })?;
    let value = values
        .next()
        .and_then(DataValue::as_f32)
        .filter(|value| value.is_finite())
        .ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "AnimTask AnimData has an invalid keyframe value",
            )
        })?;

    Ok(AnimTaskKeyframe { code, value })
}

impl MissionFlowRuntime {
    /// Advances one `AnimTask` run state and its `AnimData` parameter stream.
    pub(in crate::flow) fn step_anim_task(&mut self, index: usize, delta_seconds: f64) {
        let has_run = self.execution.tasks[index]
            .task_state
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let condition = if has_run {
            self.expression_truthy(index, "Run").unwrap_or(false)
        } else {
            self.task_flag(index, "isRun")
        };
        let running = self.task_container_enabled(index) && condition;

        let start_time = self.execution.time_seconds - delta_seconds;
        let start_tick = ticks_from_seconds(start_time);
        let current_tick = ticks_from_seconds(self.execution.time_seconds);
        let frame_ticks = current_tick.saturating_sub(start_tick);
        let ticks = match &mut self.execution.tasks[index].object.behavior {
            ObjectBehavior::AnimTask { state } => {
                state.clear_frame_dispatches();

                if running {
                    state.advance(frame_ticks)
                } else {
                    state.gate_disabled();

                    0
                }
            }
            _ => 0,
        };

        if ticks > 0 {
            let value = self.execution.tasks[index]
                .task_state
                .integers
                .entry("nTick".to_owned())
                .or_insert(0);

            *value += ticks as i64;
        }

        self.execution.tasks[index].set_flag("isRun", running);
        self.sync_task_symbols(index);
    }

    /// Binds every `AnimTask` target id to its projected raw task index.
    pub(in crate::flow) fn bind_anim_task_targets(&mut self, records: &[GameplayTaskRecord]) {
        for task in &mut self.execution.tasks {
            let ObjectBehavior::AnimTask { state } = &mut task.object.behavior else {
                continue;
            };
            let target_id = state.target_task_id();

            if target_id < 0 {
                continue;
            }

            if let Some(target) = records
                .iter()
                .find(|record| record.header.task_id == target_id)
            {
                let task_type = TaskType::from_name(&target.type_name);
                state.bind_target(target.header.raw_task_index, task_type);
            }
        }
    }

    /// Applies every `AnimTask` initial script-write reset dispatch once.
    pub(in crate::flow) fn script_write_anim_tasks(&mut self) {
        for task in &mut self.execution.tasks {
            let ObjectBehavior::AnimTask { state } = &mut task.object.behavior else {
                continue;
            };

            state.script_write();
        }
    }

    /// Returns current `AnimTask` stream snapshots for downstream consumers.
    #[must_use]
    pub fn anim_task_drives(&self) -> Vec<AnimTaskDrive> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| {
                let ObjectBehavior::AnimTask { state } = &task.object.behavior else {
                    return None;
                };

                Some(AnimTaskDrive {
                    anim_task_id: task.task_state.task_id,
                    target_task_id: state.target_task_id(),
                    target_raw_task_index: state.target_raw_task_index(),
                    running: task.task_state.flags.get("isRun").copied().unwrap_or(false),
                    tick: task.task_state.integers.get("nTick").copied().unwrap_or(0),
                    dispatch_count: state.last_dispatch_count(),
                    parameters: state.parameter_snapshot(),
                    dispatches: state.frame_dispatches.clone(),
                })
            })
            .collect()
    }
}
