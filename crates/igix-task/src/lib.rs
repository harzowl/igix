#![deny(unsafe_code)]

//! Bevy-free typed task runtime and task-field expression engine.
//!
//! The crate provides the deterministic task host foundation used by recovered
//! mission, AI, animation, object, vehicle and audio task families: a parsed
//! task-expression language with an environment hook, a typed task registry
//! with inheritance and event subscriptions, ordered task hierarchy,
//! lifecycle callbacks, a priority event queue and task-scoped symbols.

pub mod expression;
pub mod runtime;
mod script;

pub use expression::{BinaryOp, Expr, ExpressionEnvironment, ExpressionError, Scalar, UnaryOp};
pub use runtime::{
    EventPayload, EventSlot, EventTarget, TaskContext, TaskError, TaskId, TaskRuntime, TaskState,
    TaskTypeId,
};
pub use script::{ScriptTask, evaluate_runtime_expression};

#[cfg(test)]
mod script_tests;

#[cfg(test)]
mod tests;
