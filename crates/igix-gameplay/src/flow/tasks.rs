//! Mission-flow task-specific state transitions.

use crate::error::GameplayError;

use super::runtime::MissionFlowRuntime;
use super::state::FlowTask;
use super::types::FlowObjective;
use super::types::{MissionFlowOutcome, MissionFlowTransition};

impl MissionFlowRuntime {
    /// Evaluates `LevelFlow` complete/failed expressions and increments tick.
    pub(super) fn step_level_flow(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let tick = self.tasks[index]
            .integers
            .get("nTick")
            .copied()
            .unwrap_or(0)
            .saturating_add(1);

        self.tasks[index].integers.insert("nTick".to_owned(), tick);
        self.sync_task_symbols(index);

        let complete = self.task_flag(index, "isComplete") || self.task_flag(index, "Complete");
        let failed = self.task_flag(index, "isFailed") || self.task_flag(index, "Failed");

        self.tasks[index]
            .flags
            .insert("isComplete".to_owned(), complete);
        self.tasks[index]
            .flags
            .insert("isFailed".to_owned(), failed);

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
    pub(super) fn step_timer(&mut self, index: usize) -> Result<(), GameplayError> {
        let on = self.tasks[index]
            .flags
            .get("On")
            .copied()
            .unwrap_or(self.task_flag(index, "isRun"));
        let reset = self.task_flag(index, "Reset");

        if reset {
            self.tasks[index].integers.insert("nTick".to_owned(), 0);
        }

        if on {
            let current = self.tasks[index]
                .integers
                .get("nTick")
                .copied()
                .unwrap_or(0);

            self.tasks[index]
                .integers
                .insert("nTick".to_owned(), current.saturating_add(1));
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
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let has_run_expression = self.tasks[index]
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let running = if has_run_expression {
            self.task_flag(index, "Run")
        } else {
            self.task_flag(index, "isRunning")
        };
        let reset = self.task_flag(index, "Reset");

        if reset {
            self.tasks[index].integers.insert("nTick".to_owned(), 0);
            self.tasks[index]
                .flags
                .insert("isFinished".to_owned(), false);
        }

        if running {
            let tick = self.tasks[index]
                .integers
                .get("nTick")
                .copied()
                .unwrap_or(0)
                + 1;

            self.tasks[index].integers.insert("nTick".to_owned(), tick);
            self.tasks[index].flags.insert("isRunning".to_owned(), true);
        } else if self.tasks[index]
            .flags
            .get("isRunning")
            .copied()
            .unwrap_or(false)
        {
            self.tasks[index]
                .flags
                .insert("isRunning".to_owned(), false);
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

        if enabled != self.tasks[index].last_enabled {
            transitions.push(MissionFlowTransition::ContainerChanged {
                script_name: self.tasks[index].script_name.clone(),
                enabled,
            });
        }

        self.tasks[index].last_enabled = enabled;
        self.tasks[index]
            .flags
            .insert("isRunning".to_owned(), enabled);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates all `DefineComputerObjective` expression slots into objectives.
    pub(super) fn step_objectives(
        &mut self,
        index: usize,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let names: Vec<String> = self.tasks[index]
            .expressions
            .iter()
            .map(|expression| expression.name.clone())
            .collect();
        let mut entries = Vec::new();

        for name in names {
            let value = self.task_flag(index, &name);
            let lower = name.to_ascii_lowercase();
            let failed = lower.contains("fail");

            entries.push(FlowObjective {
                label: objective_label(&name),
                complete: value && !failed,
                failed: value && failed,
            });
        }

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

    /// Applies `EditVariable` expressions to its `nValue`.
    pub(super) fn step_variable(&mut self, index: usize) -> Result<(), GameplayError> {
        let mut value = self.tasks[index]
            .integers
            .get("nValue")
            .copied()
            .unwrap_or(0);

        let names: Vec<String> = self.tasks[index]
            .expressions
            .iter()
            .map(|expression| expression.name.clone())
            .collect();

        for (expression_index, name) in names.into_iter().enumerate() {
            let lower = name.to_ascii_lowercase();
            let delta = self
                .evaluate_task_expression(index, expression_index)?
                .as_int()
                .unwrap_or(0);

            if lower.contains("sub") {
                value -= delta;
            } else if lower.contains("set") {
                value = delta;
            } else {
                value += delta;
            }
        }

        self.tasks[index]
            .integers
            .insert("nValue".to_owned(), value);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Exposes `AreaActivate` boolean activity condition as `nActive`.
    pub(super) fn step_area(&mut self, index: usize) -> Result<(), GameplayError> {
        let active = self.tasks[index]
            .expressions
            .iter()
            .any(|_| self.task_flag(index, "Condition"))
            || self.task_flag(index, "nActive");
        let amount = i64::from(active);

        self.tasks[index]
            .integers
            .insert("nActive".to_owned(), amount);
        self.sync_task_symbols(index);

        Ok(())
    }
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
            task.flags.insert("isRunning".to_owned(), false);
            task.flags.insert("isFinished".to_owned(), false);
            task.integers.insert("nTick".to_owned(), 0);
        }
        "ConditionalContainer" => {
            task.flags.insert("isRunning".to_owned(), false);
        }
        "AreaActivate" | "EditVariable" => {
            task.integers.insert("nActive".to_owned(), 0);
            task.integers.insert("nValue".to_owned(), 0);
        }
        _ => {}
    }
}

/// Strips Complete/Failed suffixes to form a display objective label.
pub(super) fn objective_label(name: &str) -> String {
    name.replace("Failed", "")
        .replace("Complete", "")
        .trim()
        .to_owned()
}
