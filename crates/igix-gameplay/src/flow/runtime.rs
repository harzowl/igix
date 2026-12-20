//! Expression-driven mission-flow task runtime built from projected mission data.

use std::collections::BTreeMap;

use igix_core::EnginePosition;
use igix_mission::{MissionData, MissionManifest};
use igix_qvm::{ScriptGlobals, ScriptRuntime};
use igix_task::{Expr, Scalar};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::project_mission_gameplay;
use crate::mission::{
    GameplayField, GameplayFieldValue, GameplayTaskRecord, MissionGameplayData, task_state,
};
use crate::player::WorldVector;

use super::commands::{FlowScriptState, register as register_commands};
use super::objects::{ObjectState, initialize_behavior, initialize_task_state};
use super::state::{
    FlowExpression, FlowTask, is_flow_type, scalar_from_field, task_label, ticks_from_seconds,
};
use super::tasks::initialize_task_defaults;
use super::types::{
    AreaHuman, FlowObjective, FlowStatusMessage, FlowTimer, MissionFlowOutcome,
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

    /// Living human candidates supplied for `AreaActivate` counting.
    pub(super) area_humans: Vec<AreaHuman>,

    /// Vehicle candidates supplied for `AreaActivate` counting.
    pub(super) area_vehicles: Vec<WorldVector>,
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

        for record in &projected.tasks {
            runtime.add_record(data, record)?;
        }

        Ok(runtime)
    }

    /// Builds a runtime directly from mission data by projecting gameplay tasks.
    pub fn load(data: &MissionData) -> Result<Self, GameplayError> {
        let projected = project_mission_gameplay(data)?;

        Self::from_mission(data, &projected)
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
            area_humans: Vec::new(),
            area_vehicles: Vec::new(),
        })
    }

    /// Adds one flow or state-bearing object task record.
    fn add_record(
        &mut self,
        data: &MissionData,
        record: &GameplayTaskRecord,
    ) -> Result<(), GameplayError> {
        let state_bearing = task_state::task_state_fields(&record.type_name).is_some();

        if !is_flow_type(&record.type_name) && !state_bearing {
            return Ok(());
        }

        let script_name = task_label(record);
        let scope = self.script.create_scope();
        let mut task = FlowTask {
            task_id: record.header.task_id,
            raw_task_index: record.header.raw_task_index,
            script_name: script_name.clone(),
            type_name: record.type_name.clone(),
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
            seconds: 0.0,
            fraction: 0.0,
        };

        for field in &record.fields {
            self.add_field(record, &mut task, field)?;
        }

        initialize_task_defaults(&mut task);
        initialize_task_state(&mut task);
        initialize_behavior(&mut task, record, data, self.origin_engine)?;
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

            let expression = match Expr::parse(source) {
                Ok(expression) => expression,
                Err(_) if !is_flow_type(&record.type_name) => return Ok(()),
                Err(error) => {
                    return Err(GameplayError::at(
                        GameplayErrorKind::InvalidValue,
                        &record.header.script_name,
                        0,
                        format!("{} expression: {error}", field.name),
                    ));
                }
            };

            task.expressions.push(FlowExpression {
                name: field.name.clone(),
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
    pub fn step(
        &mut self,
    ) -> Result<(MissionFlowOutcome, Vec<MissionFlowTransition>), GameplayError> {
        self.advance(1.0 / 30.0)
    }

    /// Advances flow tasks by one real elapsed time delta in seconds.
    pub fn advance(
        &mut self,
        delta_seconds: f64,
    ) -> Result<(MissionFlowOutcome, Vec<MissionFlowTransition>), GameplayError> {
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
        self.refresh_hud();

        Ok((self.outcome, transitions))
    }

    /// Evaluates one flow task and updates its script-visible state.
    fn step_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let type_name = self.tasks[index].type_name.clone();
        let script_name = self.tasks[index].script_name.clone();
        let expression_count = self.tasks[index].expressions.len();

        for expression_index in 0..expression_count {
            let field_name = self.tasks[index].expressions[expression_index].name.clone();

            if type_name == "ConditionalContainer"
                && matches!(field_name.as_str(), "Run at start" | "Run at stop")
            {
                continue;
            }

            let value = self.evaluate_task_expression(index, expression_index)?;
            let key = format!("{script_name}.{field_name}");

            self.script.set_global_symbol(key, value.to_runtime_value());

            if let Scalar::Bool { value: flag } = value {
                self.tasks[index].flags.insert(field_name, flag);
            } else if let Scalar::Int { value: number } = value {
                self.tasks[index].integers.insert(field_name, number);
            }
        }

        match type_name.as_str() {
            "LevelFlow" => self.step_level_flow(index, delta_seconds, transitions),
            "LevelTimer" => self.step_timer(index, delta_seconds),
            "StatusMessage" => self.step_status(index),
            "CutScene" => self.step_cutscene(index, delta_seconds, transitions),
            "ConditionalContainer" => self.step_container(index, transitions),
            "DefineComputerObjective" => self.step_objectives(index, transitions),
            "EditVariable" => self.step_variable(index, delta_seconds),
            "AreaActivate" => self.step_area(index),
            _ => self.step_object_task(index, delta_seconds),
        }
    }

    /// Applies status-message clearing requested by native flow commands.
    fn consume_command_effects(&mut self) {
        let serial = self.script.state().clear_messages_serial;

        if serial != self.last_clear_serial {
            self.last_clear_serial = serial;
            self.message_clear_tick = Some(self.tick);
            self.messages.clear();
        }
    }

    /// Evaluates one task expression with current symbols and `this` aliases.
    pub(super) fn evaluate_task_expression(
        &mut self,
        index: usize,
        expression_index: usize,
    ) -> Result<Scalar, GameplayError> {
        let task = &self.tasks[index];
        let scope = task.scope;
        let script_name = task.script_name.clone();
        let expression = task.expressions[expression_index].expression.clone();

        self.script.push_scope(scope).map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &script_name,
                expression_index,
                format!("flow expression scope failed: {error}"),
            )
        })?;

        let result = self.script.evaluate_parsed_expression(&expression);
        let popped = self.script.pop_scope();

        let scalar = result.map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &script_name,
                expression_index,
                format!("flow expression failed: {error}"),
            )
        })?;

        popped.map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &script_name,
                expression_index,
                format!("flow expression scope failed: {error}"),
            )
        })?;

        Ok(scalar)
    }

    /// Reads one bool flag from one task.
    pub(super) fn task_flag(&self, index: usize, name: &str) -> bool {
        self.tasks
            .get(index)
            .and_then(|task| task.flags.get(name))
            .copied()
            .unwrap_or(false)
    }

    /// Publishes task-local flags and integers to global and scoped symbols.
    pub(super) fn sync_task_symbols(&mut self, index: usize) {
        let script_name = self.tasks[index].script_name.clone();
        let scope = self.tasks[index].scope;
        let flags = self.tasks[index].flags.clone();
        let integers = self.tasks[index].integers.clone();

        for (name, value) in flags {
            self.set_task_symbol(scope, &script_name, &name, Scalar::Bool { value });
        }

        for (name, value) in integers {
            self.set_task_symbol(scope, &script_name, &name, Scalar::Int { value });
        }

        for (name, value) in self.tasks[index].reals.clone() {
            self.set_task_symbol(scope, &script_name, &name, Scalar::Float { value });
        }
    }

    /// Writes one field to its qualified global name and task-local aliases.
    fn set_task_symbol(
        &mut self,
        scope: igix_qvm::ScopeId,
        script: &str,
        name: &str,
        value: Scalar,
    ) {
        let runtime_value = value.to_runtime_value();

        self.script
            .set_global_symbol(format!("{script}.{name}"), runtime_value.clone());
        self.script
            .symbols_mut()
            .set_scope(scope, name, runtime_value.clone());
        self.script
            .symbols_mut()
            .set_scope(scope, format!("this.{name}"), runtime_value);
    }

    /// Returns the current mission outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.outcome
    }

    /// Returns the global mission tick derived from elapsed time.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Sets one external script symbol such as player health or a key flag.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Scalar) {
        self.script
            .set_global_symbol(name, value.to_runtime_value());
    }

    /// Reads one script-visible symbol value.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<Scalar> {
        self.script
            .symbol_value(name)
            .and_then(Scalar::from_runtime_value)
    }

    /// Returns the manifest next-mission id for completion chaining.
    #[must_use]
    pub fn next_mission_id(&self) -> i32 {
        self.manifest.next_mission_id
    }

    /// Returns the shared global symbol table handle for cooperating runtimes.
    #[must_use]
    pub fn globals_handle(&self) -> ScriptGlobals {
        self.script.globals_handle()
    }
}
