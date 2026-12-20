#![deny(unsafe_code)]

//! QVM v8 interpreter and schema-free native host boundary.
//!
//! The interpreter executes decoded scripts with deterministic instruction, depth
//! and stack budgets: literal pushes, scalar/bitwise/comparison/string operations,
//! branches, `JSR`/`RET`, `ASSIGN` symbol reads/writes, `BLK` skips and `CALL` with
//! lazy argument-block evaluation. `RecordingHost` preserves script variables across
//! runs and records only the closed mission, config and gameplay-definition callbacks; unknown callbacks,
//! symbols and unsupported opcodes fail closed with script path and PC. Callback
//! returns are unit values that `POP` discards, while typed use of a unit value is
//! an error.

mod error;
mod host;
mod interpreter;
mod value;
mod values;
mod vm;

pub use error::{BootstrapError, BootstrapErrorKind};
pub use host::{CallbackKind, RecordedCall, RecordingHost, VmHost};
pub use interpreter::{ExecutionLimits, ExecutionSummary, Interpreter};
pub use value::Value;
pub use vm::VmArguments;

#[cfg(test)]
mod tests;
