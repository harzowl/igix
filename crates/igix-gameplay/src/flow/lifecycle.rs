//! Mission restart and lifecycle state restoration.

use igix_mission::{MissionData, TaskTree, TaskType};

use super::commands::FlowScriptState;
use super::runtime::MissionFlowRuntime;
use super::types::MissionFlowOutcome;

impl MissionFlowRuntime {
    /// Resets runtime state for a full mission retry from mission start.
    pub fn restart(&mut self) {
        self.tick = 0;
        self.time_seconds = 0.0;
        self.last_clear_serial = 0;
        self.message_clear_tick = None;
        self.outcome = MissionFlowOutcome::Running;
        *self.script.state_mut() = FlowScriptState::default();
        self.script.symbols_mut().clear_values();
        self.objectives.clear();
        self.messages.clear();
        self.timers.clear();
        self.scamera_observer = None;
        self.object_events.clear();
        self.effect_events.clear();
        self.area_humans.clear();
        self.area_vehicles.clear();
        self.task_positions = self.task_initial_positions.clone();
        self.cutscene_active = false;
        self.cutscene_pose = None;
        self.camera_filter_mode = 1;

        for task in &mut self.tasks {
            task.flags = task.initial_flags.clone();
            task.integers = task.initial_integers.clone();
            task.reals = task.initial_reals.clone();
            task.object = task.initial_object.clone();
            task.last_enabled = false;
            task.last_finished = false;
            task.evaluated = false;
            task.last_run = false;
            task.cutscene_camera_entry = None;
            task.seconds = task.cutscene_start_seconds;
            task.fraction = 0.0;
        }

        for index in 0..self.tasks.len() {
            self.sync_task_symbols(index);
            self.sync_task_texts(index);
        }

        self.refresh_hud();
    }
}

/// Finds the nearest flow-task ancestor of a `ConditionalContainer`.
pub(super) fn nearest_ancestor_container(
    tree: &TaskTree,
    mission: &MissionData,
    raw_task_index: usize,
) -> Option<usize> {
    let mut cursor = tree.parent(raw_task_index);

    while let Some(parent) = cursor {
        if mission.raw_tasks.get(parent).is_some_and(|task| {
            TaskType::from_name(&task.type_name) == Some(TaskType::ConditionalContainer)
        }) {
            return Some(parent);
        }

        cursor = tree.parent(parent);
    }

    None
}
