//! Internal QVM VM modules.

mod control;

mod ops;
mod program;
mod state;
mod unary;

use igix_formats_qvm::QvmFile;

use crate::error::BootstrapError;
use crate::host::VmHost;
use crate::interpreter::ExecutionLimits;
use crate::value::Value;

pub(crate) use program::VmProgram;

pub(crate) use state::ExecState;
pub use state::VmArguments;

/// Outcome from executing one script module.
pub(crate) struct ScriptOutcome {
    /// Executed instruction count.
    pub(crate) instructions_executed: usize,

    /// Final top-level value.
    pub(crate) result: Value,
}

impl ScriptOutcome {
    /// Runs a decoded script against one host with deterministic budgets.
    pub(crate) fn execute<H: VmHost + ?Sized>(
        script: &str,
        file: &QvmFile<'_>,
        host: &mut H,
        limits: ExecutionLimits,
    ) -> Result<Self, BootstrapError> {
        let program = VmProgram::new(script, file);
        let mut exec = ExecState {
            limits,
            executed: 0,
            stack: Vec::new(),
            call_stack: Vec::new(),
        };
        let result = program.execute_block(host, &mut exec, 0, 1)?;

        Ok(Self {
            instructions_executed: exec.executed,
            result,
        })
    }
}
