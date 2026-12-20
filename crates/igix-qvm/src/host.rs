//! Native script callback records and QVM host trait.

use crate::error::BootstrapError;
use crate::value::Value;
use crate::vm::VmArguments;

/// One recorded native callback invocation with script path, PC and arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedCall {
    /// Logical script path supplied to the runtime run.
    pub script: String,

    /// Code-relative program counter of the CALL instruction.
    pub pc: usize,

    /// Script-visible native callback name.
    pub name: String,

    /// Evaluated argument values in declared argument-block order.
    pub arguments: Vec<Value>,
}

/// Native callback and script-symbol host used by the QVM bytecode VM.
///
/// Callback implementations receive a lazy argument cursor and may evaluate
/// argument blocks in whatever order the native callback requires. This is
/// required for live task creation, where trailing arguments may execute
/// nested callbacks under a newly-created task context.
pub trait VmHost {
    /// Invokes one native callback with lazy argument access.
    fn call(
        &mut self,
        script: &str,
        pc: usize,
        name: &str,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError>;

    /// Reads a script-visible symbol, returning `None` when it is unknown.
    fn read_symbol(&mut self, name: &str) -> Result<Option<Value>, BootstrapError>;

    /// Writes a script-visible symbol and returns the stored value.
    fn write_symbol(&mut self, name: &str, value: Value) -> Result<Value, BootstrapError>;

    /// Returns the host callback counter used in execution summaries.
    fn callback_count(&self) -> usize {
        0
    }
}
