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
                let (text, sprite, sound, cutscene, duration_ticks) = match &task.object.behavior {
                    ObjectBehavior::StatusMessage { state } => (
                        state.text_key.clone(),
                        state.sprite.clone(),
                        state.sound.clone(),
                        state.cutscene_message,
                        state.duration_ticks,
                    ),
                    _ => (String::new(), String::new(), String::new(), false, 0),
                };
                let label = if text.is_empty() {
                    task.script_name.clone()
                } else {
                    text
                };

                FlowStatusMessage {
                    task_id: task.task_id,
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
                    duration_ticks,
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

    /// Resolves localized status-message character counts for display lifetime.
    pub fn sync_status_message_text_lengths(&mut self, catalog: &crate::MessageCatalog) {
        for index in 0..self.tasks.len() {
            let Some(text_key) = self.tasks[index].object.status_message_text_key() else {
                continue;
            };
            let script_name = self.tasks[index].script_name.clone();
            let label = if text_key.is_empty() {
                script_name
            } else {
                text_key
            };
            let resolved_chars = catalog.get(&label).map_or_else(
                || format!("RM: {label}").chars().count(),
                |text| text.chars().count(),
            );

            self.tasks[index]
                .object
                .set_status_message_resolved_chars(resolved_chars);
        }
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
