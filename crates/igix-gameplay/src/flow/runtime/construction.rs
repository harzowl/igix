//! Mission-flow runtime construction and task field ingestion.

use super::*;

impl MissionFlowRuntime {
    /// Creates an empty runtime with no flow tasks.
    pub(super) fn empty(
        manifest: MissionManifest,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let mut script = ScriptRuntime::new(FlowScriptState::default());

        register_commands(&mut script).map_err(|error| GameplayError::from_bootstrap(&error))?;

        Ok(Self {
            manifest,
            execution: MissionFlowExecution {
                tasks: Vec::new(),
                tick: 0,
                time_seconds: 0.0,
                last_clear_serial: 0,
                message_clear_tick: None,
                objectives: Vec::new(),
                messages: Vec::new(),
                timers: Vec::new(),
                scamera_observer: None,
                object_events: Vec::new(),
                effect_events: Vec::new(),
                area_humans: Vec::new(),
            },
            script,
            outcome: MissionFlowOutcome::Running,
            origin_engine,
            subsystems: MissionFlowSubsystems {
                ambient_listener: None,
                area_vehicles: Vec::new(),
                task_poses: super::details::TaskPoseTables::default(),
                raw_task_poses: super::details::RawTaskPoseTables::default(),
                task_index: super::details::TaskIndexTables::default(),
                object_parent_by_raw: Vec::new(),
                container_members: Vec::new(),
                cutscene_active: false,
                cutscene_pose: None,
                camera_filter_mode: 1,
            },
        })
    }

    /// Adds one flow or state-bearing object task record.
    pub(super) fn add_record(
        &mut self,
        data: &MissionData,
        record: &GameplayTaskRecord,
        container_ancestors: Vec<usize>,
        cutscene_timeline: Option<crate::flow::cutscene::CutsceneTimeline>,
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
            task_state: crate::flow::state::FlowTaskState {
                task_id: record.header.task_id,
                raw_task_index: record.header.raw_task_index,
                script_name: script_name.clone(),
                task_type,
                type_name: record.type_name.clone(),
                symbol_keys: BTreeMap::new(),
                expressions: Vec::new(),
                flags: BTreeMap::new(),
                integers: BTreeMap::new(),
                reals: BTreeMap::new(),
                texts: BTreeMap::new(),
                initial_flags: BTreeMap::new(),
            },
            kind: TaskKind::from_task_type(task_type),
            scope,
            object: ObjectState::default(),
            runtime_state: crate::flow::state::FlowRuntimeState {
                initial_integers: BTreeMap::new(),
                initial_reals: BTreeMap::new(),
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
            },
            initial_object: ObjectState::default(),
        };

        for field in &record.fields {
            self.add_field(record, &mut task, field)?;
        }

        task.initialize_task_defaults(record)?;
        task.initialize_task_state(record)?;
        task.initialize_behavior(record, data, self.origin_engine)?;

        if task.task_state.task_type == Some(TaskType::CutScene) {
            task.runtime_state.seconds = cutscene_start_seconds;
            task.set_integer("nTick", ticks_from_seconds(cutscene_start_seconds) as i64);
        }

        let names: Vec<String> = task
            .task_state
            .flags
            .keys()
            .chain(task.task_state.integers.keys())
            .chain(task.task_state.reals.keys())
            .chain(
                task.task_state
                    .expressions
                    .iter()
                    .map(|expression| &expression.name),
            )
            .cloned()
            .collect();

        for name in &names {
            task.ensure_symbol_key(name);
        }

        task.task_state.initial_flags = task.task_state.flags.clone();
        task.runtime_state.initial_integers = task.task_state.integers.clone();
        task.runtime_state.initial_reals = task.task_state.reals.clone();
        self.execution.tasks.push(task);
        self.sync_task_symbols(self.execution.tasks.len() - 1);
        self.refresh_hud();

        Ok(())
    }

    /// Captures finalized object state snapshots after post-load target binding.
    pub(super) fn snapshot_initial_objects(&mut self) {
        for task in &mut self.execution.tasks {
            task.initial_object = task.object.clone();
        }
    }

    /// Registers one expression, flag or scalar field from a flow task.
    pub(super) fn add_field(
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
                crate::flow::objects::apply_status_message_text(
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

            let key = format!("{}.{}", task.task_state.script_name, field.name);
            task.task_state.expressions.push(FlowExpression {
                name: field.name.clone(),
                key,
                expression,
            });

            return Ok(());
        }

        if let Some(scalar) = scalar_from_field(field) {
            let key = format!("{}.{}", task.task_state.script_name, field.name);

            self.script
                .set_global_symbol(key, scalar.to_runtime_value());

            match scalar {
                Scalar::Bool { value } => {
                    task.task_state.flags.insert(field.name.clone(), value);
                }
                Scalar::Int { value } => {
                    task.task_state.integers.insert(field.name.clone(), value);
                }
                Scalar::Float { value } => {
                    task.task_state.reals.insert(field.name.clone(), value);
                }
                Scalar::Text { value } => {
                    task.task_state.texts.insert(field.name.clone(), value);
                }
            }
        }

        Ok(())
    }
}
