//! Guard generator template spawning and spawn counter state.

use igix_mission::{MissionData, TaskTree, TaskType};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::objects::init::field_int;
use crate::flow::types::MissionObjectEvent;

/// One spawned template guard instance owned by a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GuardInstance {
    /// Generator-local instance identifier.
    id: u64,

    /// Whether the host-reported guard is still active.
    alive: bool,
}

/// Mutable generator activation and counter state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct GuardGeneratorState {
    /// Maximum number of sequential guard spawns.
    max_spawns: i32,

    /// Total number of spawned guards so far.
    spawn_count: i32,

    /// Next generator-local instance identifier.
    next_instance: u64,

    /// Active spawned instance when present.
    active: Option<GuardInstance>,

    /// Script task id of the template HumanAI child.
    template_ai_task_id: i32,

    /// Raw task index of the template HumanAI child.
    template_ai_raw_index: usize,

    /// Raw task index of the template soldier child.
    template_soldier_raw_index: usize,
}

/// Output of advancing one guard generator tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::flow) struct GuardStep {
    /// Whether the generator is enabled.
    pub(in crate::flow) is_on: bool,

    /// Whether a live spawned guard exists.
    pub(in crate::flow) is_spawned: bool,

    /// Total number of spawned guards so far.
    pub(in crate::flow) spawn_count: i32,
}

impl GuardGeneratorState {
    /// Builds generator behavior and resolves its template descendants.
    pub(in crate::flow) fn from_record(
        mission: &MissionData,
        record: &crate::mission::GameplayTaskRecord,
    ) -> Result<Self, GameplayError> {
        let max_spawns = field_int(record, "Max spawns").ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "GuardGenerator task is missing its Max spawns field",
            )
        })?;
        let tree = TaskTree::build(&mission.world_state.raw_tasks);
        let raw_index = record.header.raw_task_index;
        let ai_raw = tree
            .find_descendant_type(
                &mission.world_state.raw_tasks,
                raw_index,
                TaskType::HumanAI.as_str(),
            )
            .unwrap_or(raw_index);
        let ai_task_id = mission
            .world_state
            .raw_tasks
            .get(ai_raw)
            .map_or(-1, |task| task.task_id);
        let soldier_raw = tree
            .find_descendant_type(
                &mission.world_state.raw_tasks,
                raw_index,
                TaskType::HumanSoldier.as_str(),
            )
            .or_else(|| {
                tree.find_descendant_type(
                    &mission.world_state.raw_tasks,
                    raw_index,
                    TaskType::HumanSoldierFemale.as_str(),
                )
            })
            .unwrap_or(raw_index);

        Ok(Self {
            max_spawns: max_spawns.max(0),
            spawn_count: 0,
            next_instance: 1,
            active: None,
            template_ai_task_id: ai_task_id,
            template_ai_raw_index: ai_raw,
            template_soldier_raw_index: soldier_raw,
        })
    }

    /// Reports whether a template child was resolved for spawning.
    pub(in crate::flow) fn has_template(&self) -> bool {
        self.template_ai_task_id >= 0 && self.template_ai_raw_index != usize::MAX
    }

    /// Marks the active spawned guard dead after host notification.
    pub(in crate::flow) fn report_dead(&mut self, instance_id: Option<u64>) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };

        if let Some(requested) = instance_id
            && active.id != requested
        {
            return false;
        }

        active.alive = false;
        self.active = None;

        true
    }

    /// Advances generator enable and spawn state for one 30 Hz tick.
    pub(in crate::flow) fn step(
        &mut self,
        is_on: bool,
        generator_task_id: i32,
        events: &mut Vec<MissionObjectEvent>,
    ) -> GuardStep {
        if is_on
            && self.active.is_none()
            && self.spawn_count < self.max_spawns
            && self.has_template()
        {
            let instance_id = self.next_instance;

            self.next_instance = self.next_instance.saturating_add(1);
            self.spawn_count += 1;
            self.active = Some(GuardInstance {
                id: instance_id,
                alive: true,
            });
            events.push(MissionObjectEvent::GuardSpawned {
                generator_task_id,
                template_soldier_raw_index: self.template_soldier_raw_index,
                template_ai_raw_index: self.template_ai_raw_index,
                template_ai_task_id: self.template_ai_task_id,
                instance_id,
            });
        }

        GuardStep {
            is_on,
            is_spawned: self.active.is_some(),
            spawn_count: self.spawn_count,
        }
    }
}
