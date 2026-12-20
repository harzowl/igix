//! Flow task state structs owned by the mission-flow runtime.

use std::collections::BTreeMap;

use igix_qvm::ScopeId;
use igix_task::{Expr, Scalar};

use crate::mission::{GameplayField, GameplayFieldValue, GameplayTaskRecord};

use super::objects::ObjectState;

/// One expression field owned by a mission-flow task.
#[derive(Debug)]
pub(super) struct FlowExpression {
    /// Symbol-visible field name.
    pub(super) name: String,

    /// Parsed expression evaluated each tick.
    pub(super) expression: Expr,
}

/// Runtime state for one supported mission-flow task.
#[derive(Debug)]
pub(super) struct FlowTask {
    /// Raw engine task id used by interaction and subsystem event lookups.
    pub(super) task_id: i32,

    /// Index into the lossless mission raw-task list.
    pub(super) raw_task_index: usize,

    /// Script task instance name used in symbol keys and HUD labels.
    pub(super) script_name: String,

    /// Task type name.
    pub(super) type_name: String,

    /// Task-local script scope holding short field aliases and `this` names.
    pub(super) scope: ScopeId,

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

    /// Object subsystem state and timers not directly exposed as symbols.
    pub(super) object: ObjectState,

    /// Authored and default boolean state restored on mission retry.
    pub(super) initial_flags: BTreeMap<String, bool>,

    /// Authored and default integer state restored on mission retry.
    pub(super) initial_integers: BTreeMap<String, i64>,

    /// Authored and default real state restored on mission retry.
    pub(super) initial_reals: BTreeMap<String, f64>,

    /// Initial object subsystem state restored on mission retry.
    pub(super) initial_object: ObjectState,

    /// Last enabled state for edge detection.
    pub(super) last_enabled: bool,

    /// Last finished state for cutscene transition detection.
    pub(super) last_finished: bool,

    /// Continuous elapsed seconds for timer, cutscene and level-flow counters.
    pub(super) seconds: f64,

    /// Fractional edit-variable value awaiting whole-tick publication.
    pub(super) fraction: f64,
}

/// Converts continuous seconds into whole 30 Hz task ticks with rounding slack.
pub(super) fn ticks_from_seconds(seconds: f64) -> u64 {
    ((seconds * 30.0) + 1.0e-6).floor().max(0.0) as u64
}

/// Returns whether a task type belongs to the mission-flow runtime.
pub(super) fn is_flow_type(type_name: &str) -> bool {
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
