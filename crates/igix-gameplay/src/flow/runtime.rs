//! Expression-driven mission-flow task runtime built from projected mission data.

use std::collections::BTreeMap;

use igix_mission::{MissionData, MissionManifest};
use igix_task::{Expr, Scalar};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::project_mission_gameplay;
use crate::mission::{GameplayField, GameplayFieldValue, GameplayTaskRecord, MissionGameplayData};

use super::state::{FlowEnvironment, FlowExpression, FlowTask};
use super::tasks::{initialize_task_defaults, objective_label};
use super::types::{
    FlowHudState, FlowObjective, FlowStatusMessage, FlowTimer, MissionFlowOutcome,
    MissionFlowTransition,
};

/// Deterministic mission-flow runtime driven by task expressions.
#[derive(Debug)]
pub struct MissionFlowRuntime {
    /// Mission manifest next-mission id and metadata.
    pub(super) manifest: MissionManifest,

    /// Supported flow tasks in mission task order.
    pub(super) tasks: Vec<FlowTask>,

    /// Global script-visible symbol table.
    pub(super) symbols: BTreeMap<String, Scalar>,

    /// Current gameplay tick derived from elapsed mission time.
    pub(super) tick: u64,

    /// Continuous elapsed mission time in seconds.
    time_seconds: f64,

    /// Current mission outcome.
    pub(super) outcome: MissionFlowOutcome,

    /// Computer objectives for HUD.
    pub(super) objectives: Vec<FlowObjective>,

    /// Status messages for HUD.
    messages: Vec<FlowStatusMessage>,

    /// Level timers for HUD.
    timers: Vec<FlowTimer>,
}

impl MissionFlowRuntime {
    /// Constructs a mission-flow runtime from extracted mission and projected data.
    pub fn from_mission(
        data: &MissionData,
        projected: &MissionGameplayData,
    ) -> Result<Self, GameplayError> {
        let manifest = data.manifest.clone();
        let mut runtime = Self::empty(manifest);

        for record in &projected.tasks {
            runtime.add_record(record)?;
        }

        Ok(runtime)
    }

    /// Builds a runtime directly from mission data by projecting gameplay tasks.
    pub fn load(data: &MissionData) -> Result<Self, GameplayError> {
        let projected = project_mission_gameplay(data)?;

        Self::from_mission(data, &projected)
    }

    /// Creates an empty runtime with no flow tasks.
    fn empty(manifest: MissionManifest) -> Self {
        Self {
            manifest,
            tasks: Vec::new(),
            symbols: BTreeMap::new(),
            tick: 0,
            time_seconds: 0.0,
            outcome: MissionFlowOutcome::Running,
            objectives: Vec::new(),
            messages: Vec::new(),
            timers: Vec::new(),
        }
    }

    /// Adds one supported task record or ignores unrelated gameplay tasks.
    fn add_record(&mut self, record: &GameplayTaskRecord) -> Result<(), GameplayError> {
        if !is_flow_type(&record.type_name) {
            return Ok(());
        }

        let script_name = task_label(record);
        let mut task = FlowTask {
            script_name: script_name.clone(),
            type_name: record.type_name.clone(),
            expressions: Vec::new(),
            flags: BTreeMap::new(),
            integers: BTreeMap::new(),
            last_enabled: false,
            last_finished: false,
            seconds: 0.0,
            fraction: 0.0,
        };

        for field in &record.fields {
            self.add_field(record, &mut task, field)?;
        }

        initialize_task_defaults(&mut task);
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

            let expression = Expr::parse(source).map_err(|error| {
                GameplayError::at(
                    GameplayErrorKind::InvalidValue,
                    &record.header.script_name,
                    0,
                    format!("{} expression: {error}", field.name),
                )
            })?;

            task.expressions.push(FlowExpression {
                name: field.name.clone(),
                expression,
            });

            return Ok(());
        }

        if let Some(scalar) = scalar_from_field(field) {
            let key = format!("{}.{}", task.script_name, field.name);

            self.symbols.insert(key, scalar.clone());

            match scalar {
                Scalar::Bool { value } => {
                    task.flags.insert(field.name.clone(), value);
                }
                Scalar::Int { value } => {
                    task.integers.insert(field.name.clone(), value);
                }
                _ => {}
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
            let value = self.evaluate_task_expression(index, expression_index)?;
            let field_name = self.tasks[index].expressions[expression_index].name.clone();
            let key = format!("{script_name}.{field_name}");

            self.symbols.insert(key, value.clone());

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
            _ => Ok(()),
        }
    }

    /// Evaluates one task expression with current symbols and `this` aliases.
    pub(super) fn evaluate_task_expression(
        &self,
        index: usize,
        expression_index: usize,
    ) -> Result<Scalar, GameplayError> {
        let task = &self.tasks[index];
        let mut env_symbols = self.symbols.clone();
        let prefix = format!("{}.", task.script_name);

        for (key, value) in &self.symbols {
            if let Some(rest) = key.strip_prefix(&prefix) {
                env_symbols.insert(format!("this.{rest}"), value.clone());
                env_symbols.insert(rest.to_owned(), value.clone());
            }
        }

        let mut environment = FlowEnvironment {
            symbols: &env_symbols,
        };
        let expression = &task.expressions[expression_index].expression;

        expression.evaluate(&mut environment).map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &task.script_name,
                expression_index,
                format!("flow expression failed: {error}"),
            )
        })
    }

    /// Reads one bool flag from one task.
    pub(super) fn task_flag(&self, index: usize, name: &str) -> bool {
        self.tasks
            .get(index)
            .and_then(|task| task.flags.get(name))
            .copied()
            .unwrap_or(false)
    }

    /// Copies task-local integer/flag maps into the global symbol table.
    pub(super) fn sync_task_symbols(&mut self, index: usize) {
        let script_name = self.tasks[index].script_name.clone();
        let flags = self.tasks[index].flags.clone();
        let integers = self.tasks[index].integers.clone();

        for (name, value) in flags {
            self.symbols
                .insert(format!("{script_name}.{name}"), Scalar::Bool { value });
        }

        for (name, value) in integers {
            self.symbols
                .insert(format!("{script_name}.{name}"), Scalar::Int { value });
        }
    }

    /// Rebuilds HUD objectives, messages and timers from current task state.
    fn refresh_hud(&mut self) {
        self.refresh_objectives();
        self.refresh_messages();
        self.refresh_timers();
    }

    /// Rebuilds objective rows from one computer-objective task.
    fn refresh_objectives(&mut self) {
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
    fn refresh_messages(&mut self) {
        let messages = self
            .tasks
            .iter()
            .filter(|task| task.type_name == "StatusMessage")
            .map(|task| FlowStatusMessage {
                label: task.script_name.clone(),
                sent: task.flags.get("isSendt").copied().unwrap_or(false),
                sent_tick: task.integers.get("nTickSendt").copied().unwrap_or(0) as u64,
            })
            .collect();

        self.messages = messages;
    }

    /// Rebuilds timer rows from current tasks.
    fn refresh_timers(&mut self) {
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
        self.symbols.insert(name.into(), value);
    }

    /// Reads one script-visible symbol value.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<&Scalar> {
        self.symbols.get(name)
    }

    /// Resets runtime state for a full mission retry from mission start.
    pub fn restart(&mut self) {
        self.tick = 0;
        self.time_seconds = 0.0;
        self.outcome = MissionFlowOutcome::Running;
        self.symbols.clear();
        self.objectives.clear();
        self.messages.clear();
        self.timers.clear();

        for task in &mut self.tasks {
            task.flags.clear();
            task.integers.clear();
            task.last_enabled = false;
            task.last_finished = false;
            task.seconds = 0.0;
            task.fraction = 0.0;
            initialize_task_defaults(task);
        }

        for index in 0..self.tasks.len() {
            self.sync_task_symbols(index);
        }

        self.refresh_hud();
    }

    /// Returns the manifest next-mission id for completion chaining.
    #[must_use]
    pub fn next_mission_id(&self) -> i32 {
        self.manifest.next_mission_id
    }
}

/// Converts continuous seconds into whole 30 Hz task ticks with rounding slack.
pub(super) fn ticks_from_seconds(seconds: f64) -> u64 {
    ((seconds * 30.0) + 1.0e-6).floor().max(0.0) as u64
}

/// Returns whether a task type belongs to the mission-flow runtime.
fn is_flow_type(type_name: &str) -> bool {
    matches!(
        type_name,
        "LevelFlow"
            | "LevelTimer"
            | "StatusMessage"
            | "CutScene"
            | "ConditionalContainer"
            | "DefineComputerObjective"
            | "EditVariable"
            | "AreaActivate"
    )
}

/// Chooses a stable script-visible task label from the task header.
fn task_label(record: &GameplayTaskRecord) -> String {
    if record.script_name.is_empty() {
        format!("Task_{}", record.header.task_id)
    } else {
        record.script_name.clone()
    }
}

/// Converts one typed field value into an expression scalar.
fn scalar_from_field(field: &GameplayField) -> Option<Scalar> {
    match &field.value {
        GameplayFieldValue::Int { value } => Some(Scalar::Int {
            value: i64::from(*value),
        }),
        GameplayFieldValue::Float { value } => Some(Scalar::Float {
            value: f64::from(*value),
        }),
        GameplayFieldValue::Bool { value } => Some(Scalar::Bool { value: *value }),
        GameplayFieldValue::Text { value } => Some(Scalar::Text {
            value: value.clone(),
        }),
        GameplayFieldValue::Symbol { name } => Some(Scalar::Text {
            value: name.clone(),
        }),
        _ => None,
    }
}
