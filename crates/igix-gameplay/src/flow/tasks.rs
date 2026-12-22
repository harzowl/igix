//! Mission-flow task-specific state transitions.

use igix_mission::TaskType;

use crate::error::GameplayError;
use crate::mission::GameplayTaskRecord;

use super::objects::ObjectBehavior;
use super::runtime::MissionFlowRuntime;
use super::state::FlowTask;
use super::state::ticks_from_seconds;
use super::types::FlowObjective;
use super::types::{MissionFlowOutcome, MissionFlowTransition};

impl MissionFlowRuntime {
    /// Adds real elapsed seconds and publishes whole task ticks for one task.
    fn advance_task_seconds(&mut self, index: usize, delta_seconds: f64) {
        let seconds = self.execution.tasks[index].runtime_state.seconds + delta_seconds;

        self.set_task_seconds(index, seconds);
    }

    /// Stores one task's elapsed seconds and publishes its whole tick counter.
    pub(super) fn set_task_seconds(&mut self, index: usize, seconds: f64) {
        self.execution.tasks[index].runtime_state.seconds = seconds;

        let tick = ticks_from_seconds(seconds) as i64;

        self.execution.tasks[index].set_integer("nTick", tick);
    }

    /// Clears one task's elapsed time and published tick counter.
    fn reset_task_seconds(&mut self, index: usize) {
        self.set_task_seconds(index, 0.0);
    }

    /// Evaluates `LevelFlow` complete/failed expressions and increments tick.
    pub(super) fn step_level_flow(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        self.advance_task_seconds(index, delta_seconds);
        self.sync_task_symbols(index);

        let complete = self.task_flag(index, "isComplete") || self.task_flag(index, "Complete");
        let failed = self.task_flag(index, "isFailed") || self.task_flag(index, "Failed");

        self.execution.tasks[index].set_flag("isComplete", complete);
        self.execution.tasks[index].set_flag("isFailed", failed);
        self.script.state_mut().flags.level_failed = failed;

        if failed {
            if self.outcome != MissionFlowOutcome::Failed {
                self.outcome = MissionFlowOutcome::Failed;
                transitions.push(MissionFlowTransition::Failed);
            }

            return Ok(());
        }

        if complete && self.outcome == MissionFlowOutcome::Running {
            let next = self.manifest.next_mission_id;

            self.outcome = MissionFlowOutcome::Completed {
                next_mission_id: next,
            };
            transitions.push(MissionFlowTransition::Completed {
                next_mission_id: next,
            });
        }

        Ok(())
    }

    /// Advances one `LevelTimer` from its `On` and `Reset` expressions.
    pub(super) fn step_timer(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let on = self.execution.tasks[index]
            .task_state
            .flags
            .get("On")
            .copied()
            .unwrap_or(self.task_flag(index, "isRun"));
        let reset = self.task_flag(index, "Reset");

        if reset {
            self.reset_task_seconds(index);
        }

        if on {
            self.advance_task_seconds(index, delta_seconds);
        }

        self.execution.tasks[index].set_flag("isRun", on);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates `ConditionalContainer` conditions and emits rising/falling edges.
    pub(super) fn step_container(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let enabled = self.expression_truthy(index, "Condition").unwrap_or(false);
        let was_enabled = self.execution.tasks[index].runtime_state.last_enabled;

        if enabled != was_enabled {
            if enabled {
                self.evaluate_named_expression(index, "Run at start")?;
            } else {
                self.evaluate_named_expression(index, "Run at stop")?;
            }

            transitions.push(MissionFlowTransition::ContainerChanged {
                script_name: self.execution.tasks[index].task_state.script_name.clone(),
                enabled,
            });
        }

        self.execution.tasks[index].runtime_state.last_enabled = enabled;
        self.execution.tasks[index].runtime_state.evaluated = true;
        self.execution.tasks[index].set_flag("isRun", enabled);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates all declared objective slots into complete/failed rows.
    pub(super) fn step_objectives(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let entries = self.execution.tasks[index].objective_entries();

        for objective in &entries {
            transitions.push(MissionFlowTransition::ObjectiveChanged {
                label: objective.label.clone(),
                complete: objective.complete,
                failed: objective.failed,
            });
        }

        self.execution.objectives = entries;

        Ok(())
    }

    /// Applies declared `Add` and `Sub` expressions to `EditVariable.nValue`.
    pub(super) fn step_variable(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let mut value = self.execution.tasks[index]
            .task_state
            .integers
            .get("nValue")
            .copied()
            .unwrap_or(0);
        let mut fraction = self.execution.tasks[index].runtime_state.fraction;
        let scale = delta_seconds * 30.0;
        let names: Vec<String> = self.execution.tasks[index]
            .task_state
            .expressions
            .iter()
            .map(|expression| expression.name.clone())
            .collect();

        for (expression_index, name) in names.into_iter().enumerate() {
            let delta = self
                .evaluate_task_expression(index, expression_index)?
                .as_int()
                .unwrap_or(0);

            match name.as_str() {
                "Add" => {
                    value += apply_scaled_delta(&mut fraction, (delta as f64) * scale);
                }
                "Sub" => {
                    value += apply_scaled_delta(&mut fraction, -(delta as f64) * scale);
                }
                _ => {}
            }
        }

        self.execution.tasks[index].set_integer("nValue", value);
        self.execution.tasks[index].runtime_state.fraction = fraction;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Counts matching humans and vehicles inside one loaded `AreaActivate` box.
    pub(super) fn step_area(&mut self, index: usize) -> Result<(), GameplayError> {
        let amount = match &self.execution.tasks[index].object.behavior {
            ObjectBehavior::Area { state } => {
                state.count_active(&self.execution.area_humans, &self.subsystems.area_vehicles)
            }
            _ => 0,
        };

        self.execution.tasks[index].set_integer("nActive", amount);
        self.sync_task_symbols(index);

        Ok(())
    }
}

/// Accumulates a fractional per-tick value and returns whole units.
fn apply_scaled_delta(fraction: &mut f64, delta: f64) -> i64 {
    *fraction += delta;

    let whole = fraction.trunc();

    *fraction -= whole;

    whole as i64
}

impl FlowTask {
    /// Seeds script-visible state defaults for one flow task type.
    pub(super) fn initialize_task_defaults(
        &mut self,
        record: &GameplayTaskRecord,
    ) -> Result<(), GameplayError> {
        match self.task_state.task_type {
            Some(TaskType::LevelFlow) => {
                self.set_flag("isComplete", false);
                self.set_flag("isFailed", false);
                self.set_integer("nTick", 0);
            }
            Some(TaskType::LevelTimer) => {
                self.set_flag("isRun", false);
                self.set_integer("nTick", 0);
            }
            Some(TaskType::StatusMessage) => {
                self.set_flag("isSendt", false);
                self.set_integer("nTickSendt", 0);
            }
            Some(TaskType::CutScene) => {
                self.set_flag("isRun", false);
                self.set_flag("isFinished", false);
                self.set_integer("nTick", 0);
            }
            Some(TaskType::ConditionalContainer) => {
                self.set_flag("isRun", false);
            }
            Some(TaskType::AreaActivate) => {
                self.set_integer("nActive", 0);
            }
            Some(TaskType::EditVariable) => {
                let initial = self
                    .task_state
                    .integers
                    .get("Initial value")
                    .copied()
                    .ok_or_else(|| {
                        GameplayError::missing_field(record, "EditVariable", "Initial value")
                    })?;

                self.set_integer("nValue", initial);
            }
            _ => {}
        }

        Ok(())
    }
}

/// One objective row resolved from loaded task field names.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ObjectiveSlot {
    /// Display label from the loaded text resource or field prefix.
    label: String,

    /// Resolved authored `Link To Position` task id, when non-negative.
    link_task_id: Option<i32>,

    /// Expression field name controlling completion, when present.
    complete_field: Option<String>,

    /// Expression field name controlling failure, when present.
    failed_field: Option<String>,
}

/// Accumulated objective fields keyed by their authored script prefix.
struct ObjectiveDraft {
    /// Prefix shared by completion, failure and text resource field names.
    prefix: String,

    /// Display state and controlling fields built for the prefix.
    slot: ObjectiveSlot,
}

/// Parsed objective expression field name split into prefix and kind.
struct ObjectiveField {
    /// Objective prefix shared with the text resource field.
    prefix: String,

    /// Whether the expression completes rather than fails the objective.
    complete: bool,
}

/// Builds objective rows from declared `DefineComputerObjective` fields.
impl FlowTask {
    /// Builds objective rows from declared `DefineComputerObjective` fields.
    ///
    /// The authored `Objectives Valid` expression gates the entire objective
    /// update, matching the executable objective update handler.
    pub(super) fn objective_entries(&self) -> Vec<FlowObjective> {
        if self.objectives_invalid() {
            return Vec::new();
        }

        let slots = objective_slots(self);

        slots
            .into_iter()
            .map(|slot| {
                let complete = slot
                    .complete_field
                    .as_deref()
                    .and_then(|name| self.task_state.flags.get(name).copied())
                    .unwrap_or(false);
                let failed = slot
                    .failed_field
                    .as_deref()
                    .and_then(|name| self.task_state.flags.get(name).copied())
                    .unwrap_or(false);

                FlowObjective {
                    label: slot.label,
                    link_task_id: slot.link_task_id,
                    complete: complete && !failed,
                    failed,
                }
            })
            .collect()
    }

    /// Reports whether an authored `Objectives Valid` expression is present
    /// and currently evaluates false.
    fn objectives_invalid(&self) -> bool {
        self.task_state
            .expressions
            .iter()
            .any(|expression| expression.name == "Objectives Valid")
            && !self
                .task_state
                .flags
                .get("Objectives Valid")
                .copied()
                .unwrap_or(false)
    }
}

/// Resolves objective labels, complete fields and failed fields in order.
fn objective_slots(task: &FlowTask) -> Vec<ObjectiveSlot> {
    let mut slots: Vec<ObjectiveDraft> = Vec::new();

    for expression in &task.task_state.expressions {
        let Some(field) = objective_field(&expression.name) else {
            continue;
        };

        let slot = slot_for_prefix(&mut slots, &field.prefix, task);

        if field.complete {
            slot.complete_field = Some(expression.name.clone());
        } else {
            slot.failed_field = Some(expression.name.clone());
        }
    }

    for name in task.task_state.texts.keys() {
        let Some(prefix) = name.strip_suffix(" Text Resource") else {
            continue;
        };

        let prefix = prefix.trim();

        if task
            .task_state
            .texts
            .get(name)
            .is_some_and(|text| !text.trim().is_empty())
        {
            let _ = slot_for_prefix(&mut slots, prefix, task);
        }
    }

    slots
        .into_iter()
        .map(|mut draft| {
            draft.slot.link_task_id = objective_link_task_id(task, &draft.prefix);

            draft.slot
        })
        .collect()
}

/// Resolves one objective prefix's authored non-negative position-link task id.
fn objective_link_task_id(task: &FlowTask, prefix: &str) -> Option<i32> {
    let field = format!("{prefix} Link To Position");

    task.task_state
        .integers
        .get(&field)
        .copied()
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| *value >= 0)
}

/// Returns the mutable objective slot for one prefix, creating it when absent.
fn slot_for_prefix<'a>(
    slots: &'a mut Vec<ObjectiveDraft>,
    prefix: &str,
    task: &FlowTask,
) -> &'a mut ObjectiveSlot {
    if let Some(index) = slots.iter().position(|draft| draft.prefix == prefix) {
        return &mut slots[index].slot;
    }

    let resource = format!("{prefix} Text Resource");
    let label = task
        .task_state
        .texts
        .get(&resource)
        .filter(|text| !text.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| prefix.to_owned());

    slots.push(ObjectiveDraft {
        prefix: prefix.to_owned(),
        slot: ObjectiveSlot {
            label,
            link_task_id: None,
            complete_field: None,
            failed_field: None,
        },
    });

    &mut slots.last_mut().expect("objective slot was pushed").slot
}

/// Splits one objective expression field name into prefix and kind flag.
fn objective_field(name: &str) -> Option<ObjectiveField> {
    for (suffix, complete) in [
        (" Complete Expression", true),
        (" Failed Expression", false),
        (" Complete", true),
        (" Failed", false),
    ] {
        let Some(prefix) = name.strip_suffix(suffix) else {
            continue;
        };
        let prefix = prefix.trim();

        if !prefix.is_empty() {
            return Some(ObjectiveField {
                prefix: prefix.to_owned(),
                complete,
            });
        }
    }

    None
}
