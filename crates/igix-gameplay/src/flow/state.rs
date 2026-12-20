//! Flow task state structs owned by the mission-flow runtime.

use std::collections::BTreeMap;

use igix_qvm::ScopeId;
use igix_task::{Expr, Scalar};

use crate::mission::{GameplayField, GameplayFieldValue, GameplayTaskRecord};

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

/// Chooses a stable script-visible task label from the task header.
pub(super) fn task_label(record: &GameplayTaskRecord) -> String {
    if record.script_name.is_empty() {
        format!("Task_{}", record.header.task_id)
    } else {
        record.script_name.clone()
    }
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
