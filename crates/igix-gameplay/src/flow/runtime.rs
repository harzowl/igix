//! Expression-driven mission-flow task runtime built from projected mission data.

use std::collections::{BTreeMap, HashMap};

use igix_core::EnginePosition;
use igix_mission::{MissionData, MissionManifest, TaskTree, TaskType};
use igix_qvm::ScriptRuntime;
use igix_task::{Expr, Scalar};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::{
    GameplayField, GameplayFieldValue, GameplayTaskRecord, MissionGameplayData, task_state,
};

use super::commands::{FlowScriptState, register as register_commands};
use super::cutscene::{CollectedTaskPositions, CutsceneTimeline, cutscene_start_seconds};
use super::lifecycle::ContainerAncestry;
use super::objects::{ObjectState, derives_from_object_base};
use super::state::{
    FlowExpression, FlowTask, FlowTaskState, TaskKind, is_flow_type, scalar_from_field,
    set_bool_map, set_int_map, task_label, ticks_from_seconds,
};
use super::types::{MissionFlowOutcome, MissionFlowStep, MissionFlowTransition};
use crate::coords::MissionOriginExt;

mod construction;
mod details;

pub use details::{MissionFlowExecution, MissionFlowSubsystems};

/// Deterministic mission-flow runtime driven by task expressions.
#[derive(Debug)]
pub struct MissionFlowRuntime {
    /// Mission manifest next-mission id and metadata.
    pub(super) manifest: MissionManifest,

    /// Mission-flow tasks, clock, messages, timers, objectives and queued events.
    pub(super) execution: MissionFlowExecution,

    /// Generic script runtime holding symbols and evaluating expressions.
    pub(super) script: ScriptRuntime<FlowScriptState>,

    /// Current mission outcome.
    pub(super) outcome: MissionFlowOutcome,

    /// Engine-space mission HumanPlayer origin for raw-to-local rebasing.
    pub(super) origin_engine: EnginePosition,

    /// Mission-flow vehicle, container, cutscene and camera-filter subsystem state.
    pub(super) subsystems: MissionFlowSubsystems,
}

#[bon::bon]
impl MissionFlowRuntime {
    /// Constructs a mission-flow runtime from extracted mission and projected data.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn from_mission(
        data: &MissionData,
        projected: &MissionGameplayData,
    ) -> Result<Self, GameplayError> {
        let manifest = data.world_state.manifest.clone();
        let origin_engine = data.mission_origin_engine();
        let mut runtime = Self::empty(manifest, origin_engine)?;
        let tree = TaskTree::build(&data.world_state.raw_tasks);
        let by_raw: HashMap<usize, &GameplayTaskRecord> = projected
            .tasks
            .iter()
            .map(|record| (record.header.raw_task_index, record))
            .collect();
        let collected_positions = CollectedTaskPositions::collect(data, &tree, &projected.tasks);
        runtime.subsystems.raw_task_poses.initial_positions =
            collected_positions.raw_positions.clone();
        runtime.subsystems.raw_task_poses.positions = collected_positions.raw_positions;
        runtime.subsystems.task_poses.initial_positions =
            collected_positions.task_positions.clone();
        runtime.subsystems.task_poses.positions = collected_positions.task_positions;

        for record in &projected.tasks {
            let raw = record.header.raw_task_index;

            if record.header.task_id >= 0 {
                runtime
                    .subsystems
                    .task_index
                    .raw_to_task_id
                    .insert(raw, record.header.task_id);
                runtime
                    .subsystems
                    .task_index
                    .task_to_raw
                    .entry(record.header.task_id)
                    .or_insert(raw);
            }
        }

        runtime.subsystems.object_parent_by_raw = (0..data.world_state.raw_tasks.len())
            .map(|raw| {
                tree.ancestors(raw).into_iter().find(|parent| {
                    data.world_state
                        .raw_tasks
                        .get(*parent)
                        .is_some_and(|task| derives_from_object_base(&task.type_name))
                })
            })
            .collect();

        let raw_to_task: HashMap<usize, usize> = projected
            .tasks
            .iter()
            .filter(|record| {
                let task_type = TaskType::from_name(&record.type_name);

                is_flow_type(task_type) || task_state::task_state_fields(task_type).is_some()
            })
            .enumerate()
            .map(|(index, record)| (record.header.raw_task_index, index))
            .collect();

        let ContainerAncestry {
            by_raw: container_ancestors_by_raw,
            members: container_members,
        } = ContainerAncestry::build(&tree, data, &raw_to_task);

        for record in &projected.tasks {
            let raw = record.header.raw_task_index;
            let container_ancestors = container_ancestors_by_raw
                .get(raw)
                .cloned()
                .unwrap_or_default();
            let is_cutscene = TaskType::from_name(&record.type_name) == Some(TaskType::CutScene);
            let cutscene_timeline = if is_cutscene {
                CutsceneTimeline::build(&by_raw, &tree, record)?
            } else {
                None
            };
            let cutscene_start_seconds = if is_cutscene {
                cutscene_start_seconds(record)?
            } else {
                0.0
            };

            runtime.add_record(
                data,
                record,
                container_ancestors,
                cutscene_timeline,
                cutscene_start_seconds,
            )?;
        }

        runtime.subsystems.container_members = container_members;
        runtime.bind_anim_task_targets(&projected.tasks);
        runtime.script_write_anim_tasks();
        runtime.snapshot_initial_objects();

        Ok(runtime)
    }

    /// Advances one reference 1/30 second mission-flow step.
    pub fn step(&mut self) -> Result<MissionFlowStep, GameplayError> {
        self.advance(1.0 / 30.0)
    }

    /// Advances flow tasks by one real elapsed time delta in seconds.
    pub fn advance(&mut self, delta_seconds: f64) -> Result<MissionFlowStep, GameplayError> {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        self.execution.time_seconds += delta;
        self.execution.tick = ticks_from_seconds(self.execution.time_seconds);

        let mut transitions = Vec::new();

        for index in 0..self.execution.tasks.len() {
            self.step_task(index, delta, &mut transitions)?;
        }

        self.consume_command_effects();
        self.update_cutscene_camera();
        self.refresh_hud();

        Ok(MissionFlowStep {
            outcome: self.outcome,
            transitions,
        })
    }

    /// Iterates one task's compiled ancestor container tasks.
    fn task_container_parents(&self, index: usize) -> impl Iterator<Item = Option<&FlowTask>> {
        self.execution.tasks[index]
            .runtime_state
            .container_ancestors
            .iter()
            .map(|parent| self.execution.tasks.get(*parent))
    }

    /// Reports whether every ancestor conditional container currently enables one task.
    pub(in crate::flow) fn task_container_enabled(&self, index: usize) -> bool {
        self.task_container_parents(index).all(|parent| {
            parent.is_some_and(|task| task.task_state.flags.get("isRun").copied().unwrap_or(false))
        })
    }

    /// Reports whether task updates are allowed before initial container evaluation.
    fn task_update_allowed(&self, index: usize) -> bool {
        self.task_container_parents(index).all(|parent| {
            parent.is_some_and(|task| {
                !task.runtime_state.evaluated
                    || task.task_state.flags.get("isRun").copied().unwrap_or(false)
            })
        })
    }

    /// Evaluates one flow task and updates its script-visible state.
    fn step_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let kind = self.execution.tasks[index].kind;
        let task_type = self.execution.tasks[index].task_state.task_type;

        // Recovered ConditionalContainer updates stop dispatching child task
        // updates while disabled. Sound/ambient/animation drivers observe the
        // gate themselves, and weather/smoke presentation continues stepping.
        if kind != TaskKind::ConditionalContainer
            && !self.task_update_allowed(index)
            && !matches!(
                task_type,
                Some(
                    TaskType::AnimTask
                        | TaskType::ConditionalSound
                        | TaskType::AmbientArea
                        | TaskType::Smoke
                        | TaskType::RainEffect
                )
            )
        {
            if kind == TaskKind::Object {
                self.execution.tasks[index].object.audio.active_sound = None;
            }

            return Ok(());
        }

        let expression_count = self.execution.tasks[index].task_state.expressions.len();

        for expression_index in 0..expression_count {
            let skip = {
                let expression =
                    &self.execution.tasks[index].task_state.expressions[expression_index];

                kind == TaskKind::ConditionalContainer
                    && matches!(expression.name.as_str(), "Run at start" | "Run at stop")
            };

            if skip {
                continue;
            }

            let value = self.evaluate_task_expression(index, expression_index)?;
            let key = &self.execution.tasks[index].task_state.expressions[expression_index].key;

            self.script
                .set_global_symbol_ref(key, value.to_runtime_value());

            let FlowTaskState {
                expressions,
                flags,
                integers,
                reals,
                ..
            } = &mut self.execution.tasks[index].task_state;
            let field_name = &expressions[expression_index].name;

            match value {
                Scalar::Bool { value: flag } => {
                    set_bool_map(flags, field_name, flag);
                    integers.remove(field_name);
                    reals.remove(field_name);
                }
                Scalar::Int { value: number } => {
                    set_int_map(integers, field_name, number);
                    flags.remove(field_name);
                    reals.remove(field_name);
                }
                Scalar::Float { value: number } => {
                    reals.insert(field_name.clone(), number);
                    flags.remove(field_name);
                    integers.remove(field_name);
                }
                _ => {
                    flags.remove(field_name);
                    integers.remove(field_name);
                    reals.remove(field_name);
                }
            }
        }

        match kind {
            TaskKind::LevelFlow => self.step_level_flow(index, delta_seconds, transitions),
            TaskKind::LevelTimer => self.step_timer(index, delta_seconds),
            TaskKind::StatusMessage => {
                self.step_status_message(index);

                Ok(())
            }
            TaskKind::CutScene => self.step_cutscene(index, delta_seconds, transitions),
            TaskKind::ConditionalContainer => self.step_container(index, transitions),
            TaskKind::DefineComputerObjective => self.step_objectives(index, transitions),
            TaskKind::EditVariable => self.step_variable(index, delta_seconds),
            TaskKind::AreaActivate => self.step_area(index),
            TaskKind::Object => self.step_object_task(index, delta_seconds),
        }
    }
}
