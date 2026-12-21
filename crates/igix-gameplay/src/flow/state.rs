//! Flow task state structs owned by the mission-flow runtime.

use std::collections::BTreeMap;

use igix_mission::TaskType;
use igix_qvm::ScopeId;
use igix_task::{Expr, Scalar};

use crate::mission::{GameplayField, GameplayFieldValue, GameplayTaskRecord};

use super::objects::ObjectState;

/// One expression field owned by a mission-flow task.
#[derive(Debug)]
pub(super) struct FlowExpression {
    /// Symbol-visible field name.
    pub(super) name: String,

    /// Precomputed global script symbol key `<task>.<field>`.
    pub(super) key: String,

    /// Parsed expression evaluated each tick.
    pub(super) expression: Expr,
}

/// Precomputed script symbol keys for one task field.
#[derive(Debug)]
pub(super) struct FlowSymbolKeys {
    /// Qualified global symbol name `<task>.<field>`.
    pub(super) global: String,

    /// Task-local alias for `this.<field>`.
    pub(super) this_scoped: String,
}

/// Supported mission-flow task categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TaskKind {
    /// Level completion/failure flow task.
    LevelFlow,

    /// Mission timer task.
    LevelTimer,

    /// Status-message task.
    StatusMessage,

    /// Cutscene state task.
    CutScene,

    /// Conditional container task.
    ConditionalContainer,

    /// Computer objective task.
    DefineComputerObjective,

    /// Script variable edit task.
    EditVariable,

    /// Area occupant counting task.
    AreaActivate,

    /// State-bearing mission object task.
    Object,
}

impl TaskKind {
    /// Classifies one resolved task type for per-frame dispatch.
    pub(super) fn from_task_type(task_type: Option<TaskType>) -> Self {
        match task_type {
            Some(TaskType::LevelFlow) => Self::LevelFlow,
            Some(TaskType::LevelTimer) => Self::LevelTimer,
            Some(TaskType::StatusMessage) => Self::StatusMessage,
            Some(TaskType::CutScene) => Self::CutScene,
            Some(TaskType::ConditionalContainer) => Self::ConditionalContainer,
            Some(TaskType::DefineComputerObjective) => Self::DefineComputerObjective,
            Some(TaskType::EditVariable) => Self::EditVariable,
            Some(TaskType::AreaActivate) => Self::AreaActivate,
            _ => Self::Object,
        }
    }
}

/// One mission raw task gated by its ancestor `ConditionalContainer` tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ContainerMember {
    /// Raw mission task index owned by this member.
    pub(super) raw_task_index: usize,

    /// Compiled flow-task indices of every ancestor container, nearest first.
    pub(super) container_tasks: Vec<usize>,
}

/// Per-task identity, script expressions, symbols and authored value state.
#[derive(Debug)]
pub(super) struct FlowTaskState {
    /// Raw engine task id used by interaction and subsystem event lookups.
    pub(super) task_id: i32,

    /// Index into the lossless mission raw-task list.
    pub(super) raw_task_index: usize,

    /// Script task instance name used in symbol keys and HUD labels.
    pub(super) script_name: String,

    /// Task type name.
    pub(super) type_name: String,

    /// Canonical task type when the name is recognized.
    pub(super) task_type: Option<TaskType>,

    /// Precomputed symbol keys keyed by declared field name.
    pub(super) symbol_keys: BTreeMap<String, FlowSymbolKeys>,

    /// Variable-expression fields in declaration order.
    pub(super) expressions: Vec<FlowExpression>,

    /// Boolean state fields exposed as `<task>.<field>`.
    pub(super) flags: BTreeMap<String, bool>,

    /// Integer state fields exposed as `<task>.<field>`.
    pub(super) integers: BTreeMap<String, i64>,

    /// Authored floating-point fields used by object timing and tuning.
    pub(super) reals: BTreeMap<String, f64>,

    /// Authored fixed-text and symbol fields keyed by declared field name.
    pub(super) texts: BTreeMap<String, String>,

    /// Authored and default boolean state restored on mission retry.
    pub(super) initial_flags: BTreeMap<String, bool>,
}

/// Per-task retry snapshots, enable and finish flags, containers and cutscene timeline.
#[derive(Debug)]
pub(super) struct FlowRuntimeState {
    /// Authored and default integer state restored on mission retry.
    pub(super) initial_integers: BTreeMap<String, i64>,

    /// Authored and default real state restored on mission retry.
    pub(super) initial_reals: BTreeMap<String, f64>,

    /// Last enabled state for edge detection.
    pub(super) last_enabled: bool,

    /// Last finished state for cutscene transition detection.
    pub(super) last_finished: bool,

    /// Compiled flow-task indices of every ancestor `ConditionalContainer`, nearest first.
    pub(super) container_ancestors: Vec<usize>,

    /// Whether a container has evaluated its condition at least once.
    pub(super) evaluated: bool,

    /// Previous cutscene run state for start/stop expression edges.
    pub(super) last_run: bool,

    /// Loaded cutscene camera timeline owned by a `CutScene`, when present.
    pub(super) cutscene_timeline: Option<super::cutscene::CutsceneTimeline>,

    /// Authored `CutScene` start offset restored at load and retry.
    pub(super) cutscene_start_seconds: f64,

    /// Active cutscene camera keyframe index used for filter-mode edges.
    pub(super) cutscene_camera_entry: Option<usize>,

    /// Continuous elapsed seconds for timer, cutscene and level-flow counters.
    pub(super) seconds: f64,

    /// Fractional edit-variable value awaiting whole-tick publication.
    pub(super) fraction: f64,
}

/// Runtime state for one supported mission-flow task.
#[derive(Debug)]
pub(super) struct FlowTask {
    /// Per-task identity, script expressions, symbols and authored value state.
    pub(super) task_state: FlowTaskState,

    /// Classified task category used by per-frame dispatch.
    pub(super) kind: TaskKind,

    /// Task-local script scope holding short field aliases and `this` names.
    pub(super) scope: ScopeId,

    /// Object subsystem state and timers not directly exposed as symbols.
    pub(super) object: ObjectState,

    /// Per-task retry snapshots, enable and finish flags, containers and cutscene timeline.
    pub(super) runtime_state: FlowRuntimeState,

    /// Initial object subsystem state restored on mission retry.
    pub(super) initial_object: ObjectState,
}

impl FlowTask {
    /// Stores one boolean state field without reallocating an existing key.
    pub(super) fn set_flag(&mut self, name: &str, value: bool) {
        set_bool_map(&mut self.task_state.flags, name, value);
    }

    /// Stores one integer state field without reallocating an existing key.
    pub(super) fn set_integer(&mut self, name: &str, value: i64) {
        set_int_map(&mut self.task_state.integers, name, value);
    }

    /// Stores one floating-point state field without reallocating an existing key.
    pub(super) fn set_real(&mut self, name: &str, value: f64) {
        set_map_value(&mut self.task_state.reals, name, value);
    }

    /// Ensures precomputed symbol keys exist for one declared field name.
    pub(super) fn ensure_symbol_key(&mut self, name: &str) {
        if self.task_state.symbol_keys.contains_key(name) {
            return;
        }

        let global = format!("{}.{}", self.task_state.script_name, name);
        let this_scoped = format!("this.{name}");

        self.task_state.symbol_keys.insert(
            name.to_owned(),
            FlowSymbolKeys {
                global,
                this_scoped,
            },
        );
    }
}

/// Stores one boolean value while reusing an existing map key.
pub(super) fn set_bool_map(map: &mut BTreeMap<String, bool>, name: &str, value: bool) {
    set_map_value(map, name, value);
}

/// Stores one integer value while reusing an existing map key.
pub(super) fn set_int_map(map: &mut BTreeMap<String, i64>, name: &str, value: i64) {
    set_map_value(map, name, value);
}

/// Stores one map value while updating an existing slot without reallocating its key.
fn set_map_value<T: PartialEq>(map: &mut BTreeMap<String, T>, name: &str, value: T) {
    if let Some(slot) = map.get_mut(name) {
        if *slot != value {
            *slot = value;
        }
    } else {
        map.insert(name.to_owned(), value);
    }
}

/// Converts continuous seconds into whole 30 Hz task ticks with rounding slack.
pub(super) fn ticks_from_seconds(seconds: f64) -> u64 {
    ((seconds * 30.0) + 1.0e-6).floor().max(0.0) as u64
}

/// Returns whether a resolved task type belongs to the mission-flow runtime.
pub(super) fn is_flow_type(task_type: Option<TaskType>) -> bool {
    TaskKind::from_task_type(task_type) != TaskKind::Object
}

/// Formats the engine script-visible task name `<type>_<task id>`.
pub(super) fn task_label(record: &GameplayTaskRecord) -> String {
    format!("{}_{}", record.type_name, record.header.task_id)
}

/// Converts one typed field value into an expression scalar.
pub(super) fn scalar_from_field(field: &GameplayField) -> Option<Scalar> {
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
