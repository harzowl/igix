//! Loaded `StatusMessage` presentation fields and display timing state.

use igix_qvm::ScriptRuntime;
use igix_task::Scalar;

use crate::error::GameplayError;
use crate::flow::commands::FlowScriptState;
use crate::flow::state::FlowTask;
use crate::mission::GameplayTaskRecord;

use super::super::runtime::MissionFlowRuntime;
use super::init::{field_bool, field_expression, field_float, field_text};
use super::state::ObjectBehavior;

/// Reference tick rate converting authored message duration seconds to ticks.
const TICKS_PER_SECOND: f64 = 30.0;

/// Reference normal status-list opening animation tick count.
const NORMAL_OPENING_TICKS: u64 = 9;

/// Loaded message presentation values and last observed send condition.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct StatusMessageState {
    /// Loaded message text key from the `Text` field.
    pub(in crate::flow) text_key: String,

    /// Loaded sprite token from the `Sprite` field.
    pub(in crate::flow) sprite: String,

    /// Loaded sound token from the `Sound` field.
    pub(in crate::flow) sound: String,

    /// Whether `Send` may trigger only once.
    pub(in crate::flow) send_once: bool,

    /// Loaded `Cutscene message` flag.
    pub(in crate::flow) cutscene_message: bool,

    /// Authored display duration converted to 30 Hz ticks.
    pub(in crate::flow) duration_ticks: u64,

    /// Resolved localized text character count driving typewriter lifetime.
    pub(in crate::flow) resolved_chars: usize,

    /// Last tick's `Send` condition value for repeat-send edge detection.
    pub(in crate::flow) last_send: bool,
}

impl StatusMessageState {
    /// Reads loaded presentation fields from one projected `StatusMessage` record.
    pub(in crate::flow) fn from_record(record: &GameplayTaskRecord) -> Result<Self, GameplayError> {
        let text_key = field_expression(record, "Text")
            .ok_or_else(|| GameplayError::missing_field(record, "StatusMessage", "Text"))?
            .trim()
            .to_owned();
        let resolved_chars = format!("RM: {text_key}").chars().count();
        let duration_seconds = f64::from(
            field_float(record, "Duration")
                .ok_or_else(|| GameplayError::missing_field(record, "StatusMessage", "Duration"))?
                .max(0.0),
        );
        let sprite = field_text(record, "Sprite")
            .ok_or_else(|| GameplayError::missing_field(record, "StatusMessage", "Sprite"))?;
        let sound = field_text(record, "Sound")
            .ok_or_else(|| GameplayError::missing_field(record, "StatusMessage", "Sound"))?;
        let send_once = field_bool(record, "Is send once")
            .ok_or_else(|| GameplayError::missing_field(record, "StatusMessage", "Is send once"))?;
        let cutscene_message = field_bool(record, "Cutscene message").ok_or_else(|| {
            GameplayError::missing_field(record, "StatusMessage", "Cutscene message")
        })?;

        Ok(Self {
            text_key,
            sprite,
            sound,
            send_once,
            cutscene_message,
            duration_ticks: (duration_seconds * TICKS_PER_SECOND).round() as u64,
            resolved_chars,
            last_send: false,
        })
    }
}

impl MissionFlowRuntime {
    /// Advances one loaded `StatusMessage` send latch, display completion and timers.
    pub(in crate::flow) fn step_status_message(&mut self, index: usize) {
        let send = self.task_flag(index, "Send");
        let (send_once, duration_ticks, cutscene, resolved_chars, last_send) =
            match &self.execution.tasks[index].object.behavior {
                ObjectBehavior::StatusMessage { state } => (
                    state.send_once,
                    state.duration_ticks,
                    state.cutscene_message,
                    state.resolved_chars,
                    state.last_send,
                ),
                _ => (true, 0, false, 0, false),
            };
        let finish_ticks = if cutscene {
            duration_ticks.max(1)
        } else {
            NORMAL_OPENING_TICKS + 2 * resolved_chars as u64 + duration_ticks
        };
        let was_sent = self.task_flag(index, "isSendt");

        if send && (!was_sent || (!send_once && !last_send)) {
            let tick = self.execution.tick as i64;

            self.execution.tasks[index].set_flag("isSendt", true);
            self.execution.tasks[index].set_flag("isFinishedDisplay", false);
            self.execution.tasks[index].set_integer("nTickSendt", tick);
            self.execution.tasks[index].set_integer("nFinishedDisplay", 0);
            self.execution.tasks[index].set_integer("nTicksSinceFinishedDisplay", 0);
        }

        if let ObjectBehavior::StatusMessage { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            state.last_send = send;
        }

        self.update_status_display_timing(index, finish_ticks);
        self.sync_task_symbols(index);
    }

    /// Updates display completion and post-display tick counters from the global tick.
    fn update_status_display_timing(&mut self, index: usize, finish_ticks: u64) {
        if !self.task_flag(index, "isSendt") {
            return;
        }

        let tick = self.execution.tick as i64;

        if !self.task_flag(index, "isFinishedDisplay") {
            let start = self.execution.tasks[index]
                .task_state
                .integers
                .get("nTickSendt")
                .copied()
                .unwrap_or(tick);

            if tick.saturating_sub(start) >= finish_ticks as i64 {
                self.execution.tasks[index].set_flag("isFinishedDisplay", true);
                self.execution.tasks[index].set_integer("nFinishedDisplay", tick);
                self.execution.tasks[index].set_integer("nTicksSinceFinishedDisplay", 0);
            }

            return;
        }

        let finished = self.execution.tasks[index]
            .task_state
            .integers
            .get("nFinishedDisplay")
            .copied()
            .unwrap_or(tick);

        self.execution.tasks[index].set_integer(
            "nTicksSinceFinishedDisplay",
            tick.saturating_sub(finished).max(0),
        );
    }
}

/// Stores one loaded `StatusMessage.Text` key as task text and script symbol.
pub(in crate::flow) fn apply_status_message_text(
    script: &mut ScriptRuntime<FlowScriptState>,
    task: &mut FlowTask,
    field_name: &str,
    source: &str,
) {
    let key = format!("{}.{}", task.task_state.script_name, field_name);
    let text = source.trim().to_owned();

    script.set_global_symbol_ref(
        &key,
        Scalar::Text {
            value: text.clone(),
        }
        .to_runtime_value(),
    );
    task.task_state.texts.insert(field_name.to_owned(), text);
}
