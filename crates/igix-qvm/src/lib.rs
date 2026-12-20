#![deny(unsafe_code)]

//! QVM v8 bytecode VM, generic script runtime and dynamic expression engine.
//!
//! The bytecode VM executes decoded scripts with deterministic instruction, depth
//! and stack budgets: literal pushes, scalar/bitwise/comparison/string operations,
//! branches, `JSR`/`RET`, `ASSIGN` symbol reads/writes, `BLK` skips and `CALL` with
//! lazy argument-block evaluation. `ScriptRuntime` adds persistent global and
//! task-local symbol scopes, a native function/constant registry and runtime-backed
//! expression evaluation; `RecordingHost` preserves the schema-free call recorder
//! used during bootstrap. Unknown callbacks, symbols and unsupported opcodes fail
//! closed with script path and PC. Callback returns are unit values that `POP`
//! discards, while typed use of a unit value is an error.

mod error;
pub mod expression;
mod host;
mod interpreter;
mod runtime;
mod value;
mod values;
mod vm;

pub use error::{BootstrapError, BootstrapErrorKind};
pub use host::{CallbackKind, RecordedCall, RecordingHost, VmHost};
pub use interpreter::{ExecutionLimits, ExecutionSummary, Interpreter};
pub use runtime::{NativeRegistry, ScopeId, ScriptRuntime, ScriptSymbols};
pub use value::Value;
pub use vm::VmArguments;

#[cfg(test)]
mod tests;
