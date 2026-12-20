//! Flow task state structs and expression environment binding.

use std::collections::BTreeMap;

use igix_task::{Expr, ExpressionEnvironment, ExpressionError, Scalar};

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

/// Expression environment reading a flat string-keyed scalar map.
pub(super) struct FlowEnvironment<'a> {
    /// Current symbol values.
    pub(super) symbols: &'a BTreeMap<String, Scalar>,
}

impl ExpressionEnvironment for FlowEnvironment<'_> {
    fn resolve(&mut self, name: &str) -> Result<Option<Scalar>, ExpressionError> {
        Ok(Some(
            self.symbols
                .get(name)
                .cloned()
                .unwrap_or(Scalar::Int { value: 0 }),
        ))
    }

    fn call(&mut self, _name: &str, _args: &[Scalar]) -> Result<Option<Scalar>, ExpressionError> {
        Ok(Some(Scalar::Int { value: 0 }))
    }
}
