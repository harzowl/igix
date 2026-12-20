//! Mission-flow task-specific state transitions.

use crate::error::GameplayError;

use super::objects::ObjectBehavior;
use super::runtime::MissionFlowRuntime;
use super::state::FlowTask;
use super::state::ticks_from_seconds;
use super::types::FlowObjective;
use super::types::{MissionFlowOutcome, MissionFlowTransition};

impl MissionFlowRuntime {
    /// Adds real elapsed seconds and publishes whole task ticks for one task.
    fn advance_task_seconds(&mut self, index: usize, delta_seconds: f64) {
        self.tasks[index].seconds += delta_seconds;

        let tick = ticks_from_seconds(self.tasks[index].seconds) as i64;

        self.tasks[index].integers.insert("nTick".to_owned(), tick);
    }

    /// Clears one task's elapsed time and published tick counter.
    fn reset_task_seconds(&mut self, index: usize) {
        self.tasks[index].seconds = 0.0;
        self.tasks[index].integers.insert("nTick".to_owned(), 0);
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

        self.tasks[index]
            .flags
            .insert("isComplete".to_owned(), complete);
        self.tasks[index]
            .flags
            .insert("isFailed".to_owned(), failed);
        self.script.state_mut().level_failed = failed;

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
        let on = self.tasks[index]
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

        self.tasks[index].flags.insert("isRun".to_owned(), on);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Latches `StatusMessage` send conditions and records send tick.
    pub(super) fn step_status(&mut self, index: usize) -> Result<(), GameplayError> {
        let send = self.task_flag(index, "Send");

        let was_sent = self.task_flag(index, "isSendt");

        if send {
            self.tasks[index].flags.insert("isSendt".to_owned(), true);

            if !was_sent {
                self.tasks[index]
                    .integers
                    .insert("nTickSendt".to_owned(), self.tick as i64);
            }
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances `CutScene` run/finish state from its expressions.
    pub(super) fn step_cutscene(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let has_run_expression = self.tasks[index]
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let running = if has_run_expression {
            self.task_flag(index, "Run")
        } else {
            self.task_flag(index, "isRun")
        };
        let reset = self.task_flag(index, "Reset");

        if reset {
            self.reset_task_seconds(index);
            self.tasks[index]
                .flags
                .insert("isFinished".to_owned(), false);
        }

        if running {
            self.advance_task_seconds(index, delta_seconds);
            self.tasks[index].flags.insert("isRun".to_owned(), true);
        } else if self.tasks[index]
            .flags
            .get("isRun")
            .copied()
            .unwrap_or(false)
        {
            self.tasks[index].flags.insert("isRun".to_owned(), false);
            self.tasks[index]
                .flags
                .insert("isFinished".to_owned(), true);
        }

        let finished = self.task_flag(index, "isFinished");

        if finished && !self.tasks[index].last_finished {
            transitions.push(MissionFlowTransition::CutSceneFinished {
                script_name: self.tasks[index].script_name.clone(),
            });
        }

        self.tasks[index].last_finished = finished;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates `ConditionalContainer` conditions and emits rising/falling edges.
    pub(super) fn step_container(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let enabled = self.task_flag(index, "Condition");
        let was_enabled = self.tasks[index].last_enabled;

        if enabled != was_enabled {
            if enabled {
                self.evaluate_named_expression(index, "Run at start")?;
            } else {
                self.evaluate_named_expression(index, "Run at stop")?;
            }

            transitions.push(MissionFlowTransition::ContainerChanged {
                script_name: self.tasks[index].script_name.clone(),
                enabled,
            });
        }

        self.tasks[index].last_enabled = enabled;
        self.tasks[index].flags.insert("isRun".to_owned(), enabled);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates all declared objective slots into complete/failed rows.
    pub(super) fn step_objectives(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let entries = objective_entries(&self.tasks[index]);

        for objective in &entries {
            transitions.push(MissionFlowTransition::ObjectiveChanged {
                label: objective.label.clone(),
                complete: objective.complete,
                failed: objective.failed,
            });
        }

        self.objectives = entries;

        Ok(())
    }

    /// Applies declared `Add` and `Sub` expressions to `EditVariable.nValue`.
    pub(super) fn step_variable(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let mut value = self.tasks[index]
            .integers
            .get("nValue")
            .copied()
            .unwrap_or(0);
        let mut fraction = self.tasks[index].fraction;
        let scale = delta_seconds * 30.0;
        let names: Vec<String> = self.tasks[index]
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

        self.tasks[index]
            .integers
            .insert("nValue".to_owned(), value);
        self.tasks[index].fraction = fraction;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Counts matching humans and vehicles inside one loaded `AreaActivate` box.
    pub(super) fn step_area(&mut self, index: usize) -> Result<(), GameplayError> {
        let amount = match &self.tasks[index].object.behavior {
            ObjectBehavior::Area { state } => {
                state.count_active(&self.area_humans, &self.area_vehicles)
            }
            _ => 0,
        };

        self.tasks[index]
            .integers
            .insert("nActive".to_owned(), amount);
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

/// Seeds script-visible state defaults for one flow task type.
pub(super) fn initialize_task_defaults(task: &mut FlowTask) {
    match task.type_name.as_str() {
        "LevelFlow" => {
            task.flags.insert("isComplete".to_owned(), false);
            task.flags.insert("isFailed".to_owned(), false);
            task.integers.insert("nTick".to_owned(), 0);
        }
        "LevelTimer" => {
            task.flags.insert("isRun".to_owned(), false);
            task.integers.insert("nTick".to_owned(), 0);
        }
        "StatusMessage" => {
            task.flags.insert("isSendt".to_owned(), false);
            task.integers.insert("nTickSendt".to_owned(), 0);
        }
        "CutScene" => {
            task.flags.insert("isRun".to_owned(), false);
            task.flags.insert("isFinished".to_owned(), false);
            task.integers.insert("nTick".to_owned(), 0);
        }
        "ConditionalContainer" => {
            task.flags.insert("isRun".to_owned(), false);
        }
        "AreaActivate" => {
            task.integers.insert("nActive".to_owned(), 0);
        }
        "EditVariable" => {
            let initial = task.integers.get("Initial value").copied().unwrap_or(0);

            task.integers.insert("nValue".to_owned(), initial);
        }
        _ => {}
    }
}

/// One objective row resolved from loaded task field names.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ObjectiveSlot {
    /// Display label from the loaded text resource or field prefix.
    label: String,

    /// Expression field name controlling completion, when present.
    complete_field: Option<String>,

    /// Expression field name controlling failure, when present.
    failed_field: Option<String>,
}

/// Builds objective rows from declared `DefineComputerObjective` fields.
pub(super) fn objective_entries(task: &FlowTask) -> Vec<FlowObjective> {
    let slots = objective_slots(task);

    slots
        .into_iter()
        .map(|slot| {
            let complete = slot
                .complete_field
                .as_deref()
                .and_then(|name| task.flags.get(name).copied())
                .unwrap_or(false);
            let failed = slot
                .failed_field
                .as_deref()
                .and_then(|name| task.flags.get(name).copied())
                .unwrap_or(false);

            FlowObjective {
                label: slot.label,
                complete: complete && !failed,
                failed,
            }
        })
        .collect()
}

/// Resolves objective labels, complete fields and failed fields in order.
fn objective_slots(task: &FlowTask) -> Vec<ObjectiveSlot> {
    let mut slots: Vec<(String, ObjectiveSlot)> = Vec::new();

    for expression in &task.expressions {
        let Some((prefix, complete)) = objective_field(&expression.name) else {
            continue;
        };

        let slot = slot_for_prefix(&mut slots, &prefix, task);

        if complete {
            slot.complete_field = Some(expression.name.clone());
        } else {
            slot.failed_field = Some(expression.name.clone());
        }
    }

    for name in task.texts.keys() {
        let Some(prefix) = name.strip_suffix(" Text Resource") else {
            continue;
        };

        let prefix = prefix.trim();

        if task
            .texts
            .get(name)
            .is_some_and(|text| !text.trim().is_empty())
        {
            let _ = slot_for_prefix(&mut slots, prefix, task);
        }
    }

    slots.into_iter().map(|(_, slot)| slot).collect()
}

/// Returns the mutable objective slot for one prefix, creating it when absent.
fn slot_for_prefix<'a>(
    slots: &'a mut Vec<(String, ObjectiveSlot)>,
    prefix: &str,
    task: &FlowTask,
) -> &'a mut ObjectiveSlot {
    if let Some(index) = slots.iter().position(|(existing, _)| existing == prefix) {
        return &mut slots[index].1;
    }

    let resource = format!("{prefix} Text Resource");
    let label = task
        .texts
        .get(&resource)
        .filter(|text| !text.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| prefix.to_owned());

    slots.push((
        prefix.to_owned(),
        ObjectiveSlot {
            label,
            complete_field: None,
            failed_field: None,
        },
    ));

    &mut slots.last_mut().expect("objective slot was pushed").1
}

/// Splits one objective expression field name into prefix and kind flag.
fn objective_field(name: &str) -> Option<(String, bool)> {
    for (suffix, complete) in [
        (" Complete Expression", true),
        (" Failed Expression", false),
        (" Complete", true),
        (" Failed", false),
    ] {
        if let Some(prefix) = name.strip_suffix(suffix) {
            let prefix = prefix.trim();

            if !prefix.is_empty() {
                return Some((prefix.to_owned(), complete));
            }
        }
    }

    None
}
