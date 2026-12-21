//! Mission-flow HUD snapshot assembly from live task state.

use igix_mission::TaskType;

use super::objects::ObjectBehavior;
use super::runtime::MissionFlowRuntime;
use super::tasks::objective_entries;
use super::types::{FlowHudState, FlowStatusMessage, FlowTimer};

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
            if task.task_type != Some(TaskType::DefineComputerObjective) {
                continue;
            }

            entries.extend(objective_entries(task));
        }

        self.objectives = entries;
    }

    /// Rebuilds status message rows from current tasks.
    pub(super) fn refresh_messages(&mut self) {
        let messages = self
            .tasks
            .iter()
            .filter(|task| task.task_type == Some(TaskType::StatusMessage))
            .map(|task| {
                let (text, sprite, sound, cutscene) = match &task.object.behavior {
                    ObjectBehavior::StatusMessage { state } => (
                        state.text_key.clone(),
                        state.sprite.clone(),
                        state.sound.clone(),
                        state.cutscene_message,
                    ),
                    _ => (String::new(), String::new(), String::new(), false),
                };
                let label = if text.is_empty() {
                    task.script_name.clone()
                } else {
                    text
                };

                FlowStatusMessage {
                    label,
                    sprite,
                    sound,
                    cutscene_message: cutscene,
                    sent: task.flags.get("isSendt").copied().unwrap_or(false),
                    sent_tick: task.integers.get("nTickSendt").copied().unwrap_or(0) as u64,
                    finished_display: task
                        .flags
                        .get("isFinishedDisplay")
                        .copied()
                        .unwrap_or(false),
                }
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
            .filter(|task| task.task_type == Some(TaskType::LevelTimer))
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
