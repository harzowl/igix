//! Mission restart and lifecycle state restoration.

use igix_mission::{MissionData, TaskTree, TaskType};

use std::collections::HashMap;

use super::commands::FlowScriptState;
use super::runtime::MissionFlowRuntime;
use super::state::ContainerMember;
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

/// Returns every raw `ConditionalContainer` ancestor from nearest to outermost.
pub(super) fn ancestor_container_indices(
    tree: &TaskTree,
    mission: &MissionData,
    raw_task_index: usize,
) -> Vec<usize> {
    tree.ancestors(raw_task_index)
        .into_iter()
        .filter(|parent| {
            mission.raw_tasks.get(*parent).is_some_and(|task| {
                TaskType::from_name(&task.type_name) == Some(TaskType::ConditionalContainer)
            })
        })
        .collect()
}

/// Per-raw-task container flow indices and gated member records.
pub(super) struct ContainerAncestry {
    /// Flow task indices of ancestor containers keyed by raw task index.
    pub(super) by_raw: Vec<Vec<usize>>,

    /// Tasks gated by at least one ancestor `ConditionalContainer`.
    pub(super) members: Vec<ContainerMember>,
}

impl ContainerAncestry {
    /// Builds per-raw-task ancestor container flow indices and gated member records.
    pub(super) fn build(
        tree: &TaskTree,
        mission: &MissionData,
        raw_to_task: &HashMap<usize, usize>,
    ) -> Self {
        let mut by_raw = vec![Vec::new(); mission.raw_tasks.len()];
        let mut members = Vec::new();

        for (raw, slot) in by_raw.iter_mut().enumerate() {
            let containers: Vec<usize> = ancestor_container_indices(tree, mission, raw)
                .into_iter()
                .filter_map(|parent| raw_to_task.get(&parent).copied())
                .collect();

            if !containers.is_empty() {
                members.push(ContainerMember {
                    raw_task_index: raw,
                    container_tasks: containers.clone(),
                });
            }

            *slot = containers;
        }

        Self { by_raw, members }
    }
}
