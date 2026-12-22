//! Structured bootstrap interpreter and recording-host failures.

use std::fmt;

use igix_core::{BoundaryDiagnostic, DiagnosticStage};

/// Category of bootstrap VM or recording-host failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapErrorKind {
    /// An opcode outside the implemented subset was executed.
    UnsupportedOpcode,

    /// A stack-consuming operation found an empty stack.
    StackUnderflow,

    /// Pushing a value exceeded the configured stack ceiling.
    StackOverflow,

    /// Executed instruction count exceeded the configured budget.
    InstructionBudgetExceeded,

    /// Recursive argument-block or call depth exceeded the configured budget.
    DepthBudgetExceeded,

    /// Execution reached a byte offset that is not a decoded instruction start.
    InvalidProgramCounter,

    /// CALL popped a value that is not a function identifier or string name.
    CallTargetNotCallable,

    /// A native callback name has no registered binding.
    UnknownCallback,

    /// A native script binding name was registered more than once.
    DuplicateNativeBinding,

    /// An assignment targeted a read-only script constant.
    ImmutableSymbol,

    /// A callback unit return was consumed where a typed value is required.
    UnitUsedAsValue,

    /// An operand value had a type incompatible with the executing operation.
    TypeMismatch,

    /// An identifier or symbol could not be resolved.
    UnknownSymbol,

    /// A division by zero was attempted.
    DivisionByZero,

    /// A callback or native handler failed with script/task context.
    HostFailure,
}

impl fmt::Display for BootstrapErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::UnsupportedOpcode => "unsupported QVM opcode",
            Self::StackUnderflow => "value stack underflow",
            Self::StackOverflow => "value stack limit exceeded",
            Self::InstructionBudgetExceeded => "instruction budget exceeded",
            Self::DepthBudgetExceeded => "argument block depth exceeded",
            Self::InvalidProgramCounter => "program counter is not an instruction boundary",
            Self::CallTargetNotCallable => "CALL target is not a callable symbol",
            Self::UnknownCallback => "unknown native callback",
            Self::DuplicateNativeBinding => "duplicate native script binding",
            Self::ImmutableSymbol => "read-only script symbol assignment",
            Self::UnitUsedAsValue => "unit callback return used as a value",
            Self::TypeMismatch => "operand type mismatch",
            Self::UnknownSymbol => "unknown script symbol",
            Self::DivisionByZero => "division by zero",
            Self::HostFailure => "native host failure",
        };

        formatter.write_str(message)
    }
}

/// Bootstrap failure naming the script logical path, PC and reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapError {
    /// Failure category.
    kind: BootstrapErrorKind,

    /// Logical script path supplied by the caller.
    script: String,

    /// Code-relative program counter where execution failed.
    pc: Option<usize>,

    /// Human-readable failure detail.
    reason: String,
}

#[bon::bon]
impl BootstrapError {
    /// Creates a bootstrap error at an optional code-relative PC.
    pub(crate) fn new(
        kind: BootstrapErrorKind,
        script: &str,
        pc: Option<usize>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            script: script.to_owned(),
            pc,
            reason: reason.into(),
        }
    }

    /// Creates a bootstrap error at one code-relative PC.
    pub(crate) fn at(
        kind: BootstrapErrorKind,
        script: &str,
        pc: usize,
        reason: impl Into<String>,
    ) -> Self {
        Self::new(kind, script, Some(pc), reason)
    }

    /// Creates a bootstrap error without a code-relative PC.
    pub(crate) fn without_pc(
        kind: BootstrapErrorKind,
        script: &str,
        reason: impl Into<String>,
    ) -> Self {
        Self::new(kind, script, None, reason)
    }

    /// Creates a type-mismatch bootstrap error at one code-relative PC.
    pub(crate) fn type_mismatch(
        script: &str,
        pc: Option<usize>,
        reason: impl Into<String>,
    ) -> Self {
        Self::new(BootstrapErrorKind::TypeMismatch, script, pc, reason)
    }

    /// Creates a host-failure error for a native handler returning a domain error.
    #[must_use]
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn host_failure(
        script: &str,

        #[builder(required)] pc: Option<usize>,

        #[builder(into)] reason: String,
    ) -> Self {
        Self::new(BootstrapErrorKind::HostFailure, script, pc, reason)
    }

    /// Returns the failure category.
    #[must_use]
    pub fn kind(&self) -> BootstrapErrorKind {
        self.kind
    }

    /// Returns the logical script path.
    #[must_use]
    pub fn script(&self) -> &str {
        &self.script
    }

    /// Returns the code-relative PC when one is known.
    #[must_use]
    pub fn pc(&self) -> Option<usize> {
        self.pc
    }

    /// Returns the failure reason text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Converts the failure into the shared boundary diagnostic.
    #[must_use]
    pub fn diagnostic(&self) -> BoundaryDiagnostic {
        let pc = self.pc;
        let input = self.script.clone();
        let reason = format!("{}: {}", self.kind, self.reason);

        BoundaryDiagnostic::new(DiagnosticStage::Bootstrap, input, reason)
            .maybe_offset(pc)
            .build()
    }
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.script, self.reason)?;

        if let Some(pc) = self.pc {
            write!(formatter, " (pc 0x{pc:x})")?;
        }

        Ok(())
    }
}

impl std::error::Error for BootstrapError {}
