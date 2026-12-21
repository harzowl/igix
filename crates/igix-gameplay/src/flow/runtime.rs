//! Expression-driven mission-flow task runtime built from projected mission data.

use std::collections::{BTreeMap, HashMap};

use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, MissionManifest, TaskTree, TaskType};
use igix_qvm::ScriptRuntime;
use igix_task::{Expr, Scalar};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::{
    GameplayField, GameplayFieldValue, GameplayTaskRecord, MissionGameplayData, task_state,
};
use crate::player::WorldVector;

use super::commands::{FlowScriptState, register as register_commands};
use super::cutscene::{build_cutscene_timeline, collect_task_positions, cutscene_start_seconds};
use super::lifecycle::{ContainerAncestry, container_ancestry};
use super::objects::{ObjectState, initialize_behavior, initialize_task_state};
use super::state::{
    ContainerMember, FlowExpression, FlowTask, TaskKind, is_flow_type, scalar_from_field,
    set_bool_map, set_int_map, task_label, ticks_from_seconds,
};
use super::tasks::initialize_task_defaults;
use super::types::{
    AreaHuman, FlowObjective, FlowStatusMessage, FlowTimer, MissionFlowOutcome, MissionFlowStep,
    MissionFlowTransition, MissionObjectEvent,
};
use crate::coords::mission_origin_engine;

/// Deterministic mission-flow runtime driven by task expressions.
#[derive(Debug)]
pub struct MissionFlowRuntime {
    /// Mission manifest next-mission id and metadata.
    pub(super) manifest: MissionManifest,

    /// Supported flow tasks in mission task order.
    pub(super) tasks: Vec<FlowTask>,

    /// Generic script runtime holding symbols and evaluating expressions.
    pub(super) script: ScriptRuntime<FlowScriptState>,

    /// Current gameplay tick derived from elapsed mission time.
    pub(super) tick: u64,

    /// Continuous elapsed mission time in seconds.
    pub(super) time_seconds: f64,

    /// Last observed status-message clear serial.
    pub(super) last_clear_serial: u64,

    /// Tick cutoff for clearing previously sent status messages.
    pub(super) message_clear_tick: Option<u64>,

    /// Current mission outcome.
    pub(super) outcome: MissionFlowOutcome,

    /// Computer objectives for HUD.
    pub(super) objectives: Vec<FlowObjective>,

    /// Status messages for HUD.
    pub(super) messages: Vec<FlowStatusMessage>,

    /// Level timers for HUD.
    pub(super) timers: Vec<FlowTimer>,

    /// Engine-space mission HumanPlayer origin for raw-to-local rebasing.
    pub(super) origin_engine: EnginePosition,

    /// Optional render-local player observer used by security camera cones.
    pub(super) scamera_observer: Option<WorldVector>,

    /// Native object events emitted during the latest advance calls.
    pub(super) object_events: Vec<MissionObjectEvent>,

    /// Effect simulation events emitted during the latest advance calls.
    pub(super) effect_events: Vec<crate::flow::types::MissionEffectEvent>,

    /// Living human candidates supplied for `AreaActivate` counting.
    pub(super) area_humans: Vec<AreaHuman>,

    /// Vehicle candidates supplied for `AreaActivate` counting.
    pub(super) area_vehicles: Vec<WorldVector>,

    /// Current raw task positions used by cutscene link and look-at references.
    pub(super) task_positions: HashMap<i32, RawPosition>,

    /// Initial raw task positions used to follow moving link references.
    pub(super) task_initial_positions: HashMap<i32, RawPosition>,

    /// Raw mission tasks gated by one or more ancestor conditional containers.
    pub(super) container_members: Vec<ContainerMember>,

    /// Whether a scripted cutscene is actively playing this tick.
    pub(super) cutscene_active: bool,

    /// Active interpolated cutscene camera pose for host rendering.
    pub(super) cutscene_pose: Option<super::types::CutsceneCameraPose>,

    /// Engine camera-filter mode number cycled by `BAND_UPDATE` keyframes.
    pub(super) camera_filter_mode: i32,
}

impl MissionFlowRuntime {
    /// Constructs a mission-flow runtime from extracted mission and projected data.
    pub fn from_mission(
        data: &MissionData,
        projected: &MissionGameplayData,
    ) -> Result<Self, GameplayError> {
        let manifest = data.manifest.clone();
        let origin_engine = mission_origin_engine(data);
        let mut runtime = Self::empty(manifest, origin_engine)?;
        let tree = TaskTree::build(&data.raw_tasks);
        let by_raw: HashMap<usize, &GameplayTaskRecord> = projected
            .tasks
            .iter()
            .map(|record| (record.header.raw_task_index, record))
            .collect();
        let task_positions = collect_task_positions(data, &tree, &projected.tasks);
        runtime.task_initial_positions = task_positions.clone();
        runtime.task_positions = task_positions;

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
        } = container_ancestry(&tree, data, &raw_to_task);

        for record in &projected.tasks {
            let raw = record.header.raw_task_index;
            let container_ancestors = container_ancestors_by_raw
                .get(raw)
                .cloned()
                .unwrap_or_default();
            let is_cutscene = TaskType::from_name(&record.type_name) == Some(TaskType::CutScene);
            let cutscene_timeline = if is_cutscene {
                build_cutscene_timeline(&by_raw, &tree, record)?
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

        runtime.container_members = container_members;
        runtime.bind_anim_task_targets(&projected.tasks);

        Ok(runtime)
    }

    /// Creates an empty runtime with no flow tasks.
    fn empty(
        manifest: MissionManifest,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let mut script = ScriptRuntime::new(FlowScriptState::default());

        register_commands(&mut script).map_err(|error| GameplayError::from_bootstrap(&error))?;

        Ok(Self {
            manifest,
            tasks: Vec::new(),
            script,
            tick: 0,
            time_seconds: 0.0,
            last_clear_serial: 0,
            message_clear_tick: None,
            outcome: MissionFlowOutcome::Running,
            objectives: Vec::new(),
            messages: Vec::new(),
            timers: Vec::new(),
            origin_engine,
            scamera_observer: None,
            object_events: Vec::new(),
            effect_events: Vec::new(),
            area_humans: Vec::new(),
            area_vehicles: Vec::new(),
            task_positions: HashMap::new(),
            task_initial_positions: HashMap::new(),
            container_members: Vec::new(),
            cutscene_active: false,
            cutscene_pose: None,
            camera_filter_mode: 1,
        })
    }

    /// Adds one flow or state-bearing object task record.
    fn add_record(
        &mut self,
        data: &MissionData,
        record: &GameplayTaskRecord,
        container_ancestors: Vec<usize>,
        cutscene_timeline: Option<super::cutscene::CutsceneTimeline>,
        cutscene_start_seconds: f64,
    ) -> Result<(), GameplayError> {
        let task_type = TaskType::from_name(&record.type_name);
        let state_bearing = task_state::task_state_fields(task_type).is_some();

        if !is_flow_type(task_type) && !state_bearing {
            return Ok(());
        }

        let script_name = task_label(record);
        let scope = self.script.create_scope();
        let mut task = FlowTask {
            task_id: record.header.task_id,
            raw_task_index: record.header.raw_task_index,
            script_name: script_name.clone(),
            kind: TaskKind::from_task_type(task_type),
            task_type,
            type_name: record.type_name.clone(),
            symbol_keys: BTreeMap::new(),
            scope,
            expressions: Vec::new(),
            flags: BTreeMap::new(),
            integers: BTreeMap::new(),
            reals: BTreeMap::new(),
            texts: BTreeMap::new(),
            object: ObjectState::default(),
            initial_flags: BTreeMap::new(),
            initial_integers: BTreeMap::new(),
            initial_reals: BTreeMap::new(),
            initial_object: ObjectState::default(),
            last_enabled: false,
            last_finished: false,
            container_ancestors,
            evaluated: false,
            last_run: false,
            cutscene_timeline,
            cutscene_start_seconds,
            cutscene_camera_entry: None,
            seconds: 0.0,
            fraction: 0.0,
        };

        for field in &record.fields {
            self.add_field(record, &mut task, field)?;
        }

        initialize_task_defaults(&mut task, record)?;
        initialize_task_state(&mut task, record)?;
        initialize_behavior(&mut task, record, data, self.origin_engine)?;

        if task.task_type == Some(TaskType::CutScene) {
            task.seconds = cutscene_start_seconds;
            task.set_integer("nTick", ticks_from_seconds(cutscene_start_seconds) as i64);
        }

        let names: Vec<String> = task
            .flags
            .keys()
            .chain(task.integers.keys())
            .chain(task.reals.keys())
            .chain(task.expressions.iter().map(|expression| &expression.name))
            .cloned()
            .collect();

        for name in &names {
            task.ensure_symbol_key(name);
        }

        task.initial_flags = task.flags.clone();
        task.initial_integers = task.integers.clone();
        task.initial_reals = task.reals.clone();
        task.initial_object = task.object.clone();
        self.tasks.push(task);
        self.sync_task_symbols(self.tasks.len() - 1);
        self.refresh_hud();

        Ok(())
    }

    /// Registers one expression, flag or scalar field from a flow task.
    fn add_field(
        &mut self,
        record: &GameplayTaskRecord,
        task: &mut FlowTask,
        field: &GameplayField,
    ) -> Result<(), GameplayError> {
        if let GameplayFieldValue::Expression { source } = &field.value {
            if source.trim().is_empty() {
                return Ok(());
            }

            let is_status = TaskType::from_name(&record.type_name) == Some(TaskType::StatusMessage);

            if is_status && field.name == "Text" {
                super::objects::apply_status_message_text(
                    &mut self.script,
                    task,
                    &field.name,
                    source,
                );

                return Ok(());
            }

            let expression = match Expr::parse(source) {
                Ok(expression) => expression,
                Err(_) if !is_flow_type(TaskType::from_name(&record.type_name)) => {
                    return Ok(());
                }
                Err(error) => {
                    return Err(GameplayError::at(
                        GameplayErrorKind::InvalidValue,
                        &record.header.script_name,
                        0,
                        format!("{} expression: {error}", field.name),
                    ));
                }
            };

            let key = format!("{}.{}", task.script_name, field.name);
            task.expressions.push(FlowExpression {
                name: field.name.clone(),
                key,
                expression,
            });

            return Ok(());
        }

        if let Some(scalar) = scalar_from_field(field) {
            let key = format!("{}.{}", task.script_name, field.name);

            self.script
                .set_global_symbol(key, scalar.to_runtime_value());

            match scalar {
                Scalar::Bool { value } => {
                    task.flags.insert(field.name.clone(), value);
                }
                Scalar::Int { value } => {
                    task.integers.insert(field.name.clone(), value);
                }
                Scalar::Float { value } => {
                    task.reals.insert(field.name.clone(), value);
                }
                Scalar::Text { value } => {
                    task.texts.insert(field.name.clone(), value);
                }
            }
        }

        Ok(())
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

        self.time_seconds += delta;
        self.tick = ticks_from_seconds(self.time_seconds);

        let mut transitions = Vec::new();

        for index in 0..self.tasks.len() {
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

    /// Evaluates one flow task and updates its script-visible state.
    fn step_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let kind = self.tasks[index].kind;
        let expression_count = self.tasks[index].expressions.len();

        for expression_index in 0..expression_count {
            let skip = {
                let expression = &self.tasks[index].expressions[expression_index];

                kind == TaskKind::ConditionalContainer
                    && matches!(expression.name.as_str(), "Run at start" | "Run at stop")
            };

            if skip {
                continue;
            }

            let value = self.evaluate_task_expression(index, expression_index)?;
            let key = &self.tasks[index].expressions[expression_index].key;

            self.script
                .set_global_symbol_ref(key, value.to_runtime_value());

            let FlowTask {
                expressions,
                flags,
                integers,
                reals,
                ..
            } = &mut self.tasks[index];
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
                _ => {}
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
