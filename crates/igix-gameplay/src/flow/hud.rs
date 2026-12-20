//! Mission-flow HUD snapshot assembly from live task state.

use super::runtime::MissionFlowRuntime;
use super::tasks::objective_label;
use super::types::{FlowHudState, FlowObjective, FlowStatusMessage, FlowTimer};

impl MissionFlowRuntime {
    /// Rebuilds HUD objectives, messages and timers from current task state.
    pub(super) fn refresh_hud(&mut self) {
        self.refresh_objectives();
        self.refresh_messages();
        self.refresh_timers();
    }

    /// Rebuilds objective rows from one computer-objective task.
    pub(super) fn refresh_objectives(&mut self) {
        let mut entries = Vec::new();

        for task in &self.tasks {
            if task.type_name != "DefineComputerObjective" {
                continue;
            }

            for expression in &task.expressions {
                let value = task.flags.get(&expression.name).copied().unwrap_or(false);
                let failed = expression.name.to_ascii_lowercase().contains("fail");

                entries.push(FlowObjective {
                    label: objective_label(&expression.name),
                    complete: value && !failed,
                    failed: value && failed,
                });
            }
        }

        self.objectives = entries;
    }

    /// Rebuilds status message rows from current tasks.
    pub(super) fn refresh_messages(&mut self) {
        let messages = self
            .tasks
            .iter()
            .filter(|task| task.type_name == "StatusMessage")
            .map(|task| FlowStatusMessage {
                label: task.script_name.clone(),
                sent: task.flags.get("isSendt").copied().unwrap_or(false),
                sent_tick: task.integers.get("nTickSendt").copied().unwrap_or(0) as u64,
            })
            .filter(|message| {
                self.message_clear_tick
                    .is_none_or(|cleared| message.sent_tick > cleared)
            })
            .collect();

        self.messages = messages;
    }

    /// Rebuilds timer rows from current tasks.
    pub(super) fn refresh_timers(&mut self) {
        let timers = self
            .tasks
            .iter()
            .filter(|task| task.type_name == "LevelTimer")
            .map(|task| FlowTimer {
                label: task.script_name.clone(),
                running: task.flags.get("isRun").copied().unwrap_or(false),
                ticks: task.integers.get("nTick").copied().unwrap_or(0) as u64,
            })
            .collect();

        self.timers = timers;
    }

    /// Returns a snapshot of HUD-facing mission flow state.
    #[must_use]
    pub fn hud(&self) -> FlowHudState {
        FlowHudState {
            outcome: self.outcome,
            tick: self.tick,
            objectives: self.objectives.clone(),
            messages: self.messages.clone(),
            timers: self.timers.clone(),
        }
    }
}
