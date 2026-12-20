//! Bounded QVM v8 interpreter facade.

use igix_formats_qvm::QvmFile;

use crate::error::BootstrapError;
use crate::host::{RecordingHost, VmHost};
use crate::value::Value;
use crate::vm;

/// Default cap on executed instructions for one script run.
const DEFAULT_MAX_INSTRUCTIONS: usize = 5_000_000;

/// Default nested argument-block and call depth cap.
const DEFAULT_MAX_DEPTH: usize = 64;

/// Default value stack word cap, matching the loader fallback stack size.
const DEFAULT_MAX_STACK: usize = 0x800;

/// Deterministic execution budgets for one script run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionLimits {
    /// Maximum total instructions executed across top-level and argument blocks.
    pub max_instructions: usize,

    /// Maximum nested block and call depth, with entry at depth one.
    pub max_depth: usize,

    /// Maximum values held on the shared VM stack.
    pub max_stack: usize,
}

impl Default for ExecutionLimits {
    fn default() -> Self {
        Self {
            max_instructions: DEFAULT_MAX_INSTRUCTIONS,
            max_depth: DEFAULT_MAX_DEPTH,
            max_stack: DEFAULT_MAX_STACK,
        }
    }
}

/// Outcome summary for one completed script run.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionSummary {
    /// Instructions executed across top-level and argument blocks.
    pub instructions_executed: usize,

    /// Native callbacks recorded during this run.
    pub callbacks_recorded: usize,

    /// Value returned by the top-level `BRK`.
    pub result: Value,
}

/// Immutable QVM interpreter configuration with deterministic limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interpreter {
    /// Limits applied to every run.
    limits: ExecutionLimits,
}

impl Interpreter {
    /// Creates an interpreter with default limits.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an interpreter with custom deterministic limits.
    #[must_use]
    pub fn with_limits(limits: ExecutionLimits) -> Self {
        Self { limits }
    }

    /// Returns the configured execution limits.
    #[must_use]
    pub fn limits(&self) -> ExecutionLimits {
        self.limits
    }

    /// Runs a decoded script from PC zero and records callbacks in a recording host.
    pub fn run(
        &self,
        script_path: &str,
        file: &QvmFile<'_>,
        host: &mut RecordingHost,
    ) -> Result<ExecutionSummary, BootstrapError> {
        self.run_with_host(script_path, file, host)
    }

    /// Runs a decoded script from PC zero against any native host implementation.
    pub fn run_with_host<H: VmHost + ?Sized>(
        &self,
        script_path: &str,
        file: &QvmFile<'_>,
        host: &mut H,
    ) -> Result<ExecutionSummary, BootstrapError> {
        let callbacks_before = host.callback_count();
        let outcome = vm::execute_script(script_path, file, host, self.limits)?;

        Ok(ExecutionSummary {
            instructions_executed: outcome.instructions_executed,
            callbacks_recorded: host.callback_count().saturating_sub(callbacks_before),
            result: outcome.result,
        })
    }
}
