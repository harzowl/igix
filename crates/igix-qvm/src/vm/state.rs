//! Execution state and lazy callback argument cursor.

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::VmHost;
use crate::interpreter::ExecutionLimits;
use crate::value::Value;
use crate::vm::VmProgram;
use crate::vm::control;

/// Mutable execution state shared across top-level and argument blocks.
pub(crate) struct ExecState {
    /// Deterministic execution ceilings.
    pub(crate) limits: ExecutionLimits,

    /// Total executed instruction counter.
    pub(crate) executed: usize,

    /// Shared value stack.
    pub(crate) stack: Vec<Value>,

    /// Return addresses pushed by `JSR`.
    pub(crate) call_stack: Vec<usize>,
}

impl ExecState {
    /// Pushes one value after checking the configured stack ceiling.
    pub(crate) fn push(
        &mut self,
        value: Value,
        script: &str,
        pc: usize,
    ) -> Result<(), BootstrapError> {
        if self.stack.len() >= self.limits.max_stack {
            return Err(BootstrapError::new(
                BootstrapErrorKind::StackOverflow,
                script,
                Some(pc),
                format!("stack exceeds {} values", self.limits.max_stack),
            ));
        }

        self.stack.push(value);

        Ok(())
    }

    /// Pops one value or reports the exact underflow PC.
    pub(crate) fn pop(&mut self, script: &str, pc: usize) -> Result<Value, BootstrapError> {
        self.stack.pop().ok_or_else(|| {
            BootstrapError::new(
                BootstrapErrorKind::StackUnderflow,
                script,
                Some(pc),
                "pop from empty stack",
            )
        })
    }
}

/// Lazy argument cursor passed to native callbacks.
pub struct VmArguments<'run> {
    /// Immutable script/file execution context.
    program: &'run VmProgram<'run, 'run>,

    /// Shared VM execution state.
    exec: &'run mut ExecState,

    /// Code-relative argument block addresses.
    arg_addresses: &'run [u32],

    /// Current block depth for budget checks.
    depth: usize,

    /// PC of the originating CALL instruction for diagnostics.
    call_pc: usize,
}

impl VmArguments<'_> {
    /// Creates a new argument cursor for one callback invocation.
    pub(crate) fn new<'run>(
        program: &'run VmProgram<'run, 'run>,
        exec: &'run mut ExecState,
        arg_addresses: &'run [u32],
        depth: usize,
        call_pc: usize,
    ) -> VmArguments<'run> {
        VmArguments {
            program,
            exec,
            arg_addresses,
            depth,
            call_pc,
        }
    }

    /// Returns the number of declared argument blocks.
    #[must_use]
    pub fn len(&self) -> usize {
        self.arg_addresses.len()
    }

    /// Reports whether the callback received no argument blocks.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.arg_addresses.is_empty()
    }

    /// Returns the originating CALL instruction PC.
    #[must_use]
    pub fn call_pc(&self) -> usize {
        self.call_pc
    }

    /// Evaluates one argument block by index without caching it.
    pub fn evaluate<H: VmHost + ?Sized>(
        &mut self,
        host: &mut H,
        index: usize,
    ) -> Result<Value, BootstrapError> {
        let address = self.argument_address(index)?;
        let base = self.exec.stack.len();
        let value = control::execute_block(self.program, host, self.exec, address, self.depth + 1)?;

        self.exec.stack.truncate(base);

        Ok(value)
    }

    /// Resolves one argument block address with a diagnostic on out-of-range access.
    fn argument_address(&self, index: usize) -> Result<usize, BootstrapError> {
        let Some(&address) = self.arg_addresses.get(index) else {
            return Err(BootstrapError::new(
                BootstrapErrorKind::TypeMismatch,
                self.program.script,
                Some(self.call_pc),
                format!("callback argument index {index} is out of range"),
            ));
        };

        Ok(address as usize)
    }
}
