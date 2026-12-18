#![deny(unsafe_code)]

//! Bootstrap-only QVM v8 interpreter and schema-free recording host.
//!
//! The interpreter executes the flat mission-loading subset: literal pushes,
//! unary `MINUS`, `BRA`, `CALL`, `BRK`, `POP` and eager pure-literal argument
//! blocks. Only the closed mission and config recording callbacks are recorded; unknown
//! callbacks and unsupported opcodes fail closed with script path and PC.
//! Callback returns are unit values that `POP` discards, while typed use of a
//! unit value is an error. Full control flow, script variables and native task
//! lifecycle behavior remain outside this crate.

mod error;
mod host;
mod interpreter;
mod value;
mod values;

pub use error::{BootstrapError, BootstrapErrorKind};
pub use host::{CallbackKind, RecordedCall, RecordingHost};
pub use interpreter::{ExecutionLimits, ExecutionSummary, Interpreter};
pub use value::Value;

#[cfg(test)]
mod tests;
