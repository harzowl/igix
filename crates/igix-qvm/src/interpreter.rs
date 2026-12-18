//! Bounded flat bootstrap-only QVM v8 interpreter.

use std::collections::HashMap;

use igix_formats_qvm::{Instruction, Opcode, Operand, QvmFile};

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::RecordingHost;
use crate::value::Value;
use crate::values::{branch_target, callable_name, is_literal_push, pushed_value};

/// Default cap on executed bootstrap instructions for one script run.
///
/// The cap provides broad headroom over measured mission bootstrap scripts
/// while failing closed on runaway or cyclic execution.
const DEFAULT_MAX_INSTRUCTIONS: usize = 5_000_000;

/// Default nested argument-block depth cap, matching the public VM ceiling.
const DEFAULT_MAX_DEPTH: usize = 64;

/// Default value stack word cap, matching the loader fallback stack size.
const DEFAULT_MAX_STACK: usize = 0x800;

/// Deterministic execution budgets for one bootstrap script run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionLimits {
    /// Maximum total instructions executed across top-level and argument blocks.
    pub max_instructions: usize,

    /// Maximum nested block depth, with entry at depth one.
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

/// Outcome summary for one completed bootstrap script.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionSummary {
    /// Instructions executed across top-level and argument blocks.
    pub instructions_executed: usize,

    /// Native callbacks recorded during this run.
    pub callbacks_recorded: usize,

    /// Value returned by the top-level `BRK`.
    pub result: Value,
}

/// Flat bootstrap interpreter holding deterministic execution limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interpreter {
    /// Limits applied to every run.
    limits: ExecutionLimits,
}

impl Interpreter {
    /// Creates an interpreter with default bootstrap limits.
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

    /// Runs a decoded script from PC zero and records native callbacks.
    pub fn run(
        &self,
        script_path: &str,
        file: &QvmFile<'_>,
        host: &mut RecordingHost,
    ) -> Result<ExecutionSummary, BootstrapError> {
        let instructions = file
            .instructions()
            .iter()
            .enumerate()
            .map(|(index, instruction)| (instruction.pc(), index))
            .collect::<HashMap<usize, usize>>();
        let callbacks_before = host.calls().len();
        let mut state = VmState {
            host,
            limits: self.limits,
            executed: 0,
            stack: Vec::new(),
        };
        let result = execute_block(script_path, file, &instructions, &mut state, 0, 1)?;

        Ok(ExecutionSummary {
            instructions_executed: state.executed,
            callbacks_recorded: state.host.calls().len() - callbacks_before,
            result,
        })
    }
}

/// Mutable VM state shared across top-level and argument blocks.
struct VmState<'host> {
    /// Recording host receiving callback invocations.
    host: &'host mut RecordingHost,

    /// Deterministic execution ceilings.
    limits: ExecutionLimits,

    /// Total executed instruction counter.
    executed: usize,

    /// Shared value stack.
    stack: Vec<Value>,
}

impl VmState<'_> {
    /// Pushes one value after checking the configured stack ceiling.
    fn push(&mut self, value: Value, script: &str, pc: usize) -> Result<(), BootstrapError> {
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
    fn pop(&mut self, script: &str, pc: usize) -> Result<Value, BootstrapError> {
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

/// Next execution position after one stepped instruction.
enum Step {
    /// Continue at the given code-relative PC.
    Advance {
        /// Next instruction boundary to execute.
        pc: usize,
    },

    /// A `BRK` ended the current block with a value.
    Return {
        /// Value returned to the caller or top-level summary.
        value: Value,
    },
}

/// Executes one top-level or argument block until its terminating `BRK`.
fn execute_block(
    script: &str,
    file: &QvmFile<'_>,
    index: &HashMap<usize, usize>,
    state: &mut VmState<'_>,
    start_pc: usize,
    depth: usize,
) -> Result<Value, BootstrapError> {
    if depth > state.limits.max_depth {
        return Err(BootstrapError::new(
            BootstrapErrorKind::DepthBudgetExceeded,
            script,
            Some(start_pc),
            format!("block depth exceeds {}", state.limits.max_depth),
        ));
    }

    let mut pc = start_pc;

    loop {
        match execute_step(script, file, index, state, depth, pc)? {
            Step::Advance { pc: next_pc } => pc = next_pc,
            Step::Return { value } => return Ok(value),
        }
    }
}

/// Executes one instruction and checks code and instruction budgets.
fn execute_step(
    script: &str,
    file: &QvmFile<'_>,
    index: &HashMap<usize, usize>,
    state: &mut VmState<'_>,
    depth: usize,
    pc: usize,
) -> Result<Step, BootstrapError> {
    check_step_budget(script, file.code().len(), state, pc)?;

    let instruction = instruction_at(file, index, script, pc)?;
    let opcode = instruction.opcode();

    if is_literal_push(opcode) {
        let value = pushed_value(instruction, script, pc)?;

        state.push(value, script, pc)?;

        return Ok(Step::Advance {
            pc: instruction.next_pc(),
        });
    }

    match opcode {
        Opcode::Brk => Ok(Step::Return {
            value: final_block_value(state),
        }),
        Opcode::Nop => Ok(Step::Advance { pc: pc + 1 }),
        Opcode::Pop => {
            state.pop(script, pc)?;

            Ok(Step::Advance { pc: pc + 1 })
        }
        Opcode::Bra => Ok(Step::Advance {
            pc: branch_target(instruction, script, pc)?,
        }),
        Opcode::Call => Ok(Step::Advance {
            pc: execute_call(script, pc, instruction, file, index, state, depth)?,
        }),
        Opcode::Minus => {
            execute_minus(script, state, pc)?;

            Ok(Step::Advance { pc: pc + 1 })
        }
        other => Err(BootstrapError::new(
            BootstrapErrorKind::UnsupportedOpcode,
            script,
            Some(pc),
            format!(
                "opcode {} (0x{:02x}) is outside the bootstrap subset",
                other.name(),
                other.byte()
            ),
        )),
    }
}

/// Checks code bounds and increments the instruction budget counter.
fn check_step_budget(
    script: &str,
    code_len: usize,
    state: &mut VmState<'_>,
    pc: usize,
) -> Result<(), BootstrapError> {
    if pc >= code_len {
        return Err(BootstrapError::new(
            BootstrapErrorKind::InvalidProgramCounter,
            script,
            Some(pc),
            "program counter ran past code end",
        ));
    }

    state.executed += 1;

    if state.executed > state.limits.max_instructions {
        return Err(BootstrapError::new(
            BootstrapErrorKind::InstructionBudgetExceeded,
            script,
            Some(pc),
            format!(
                "instruction budget exceeds {}",
                state.limits.max_instructions
            ),
        ));
    }

    Ok(())
}

/// Finds a decoded instruction starting exactly at a PC.
fn instruction_at<'a, 'file>(
    file: &'file QvmFile<'a>,
    index: &HashMap<usize, usize>,
    script: &str,
    pc: usize,
) -> Result<&'file Instruction<'a>, BootstrapError> {
    let Some(&instruction_index) = index.get(&pc) else {
        return Err(BootstrapError::new(
            BootstrapErrorKind::InvalidProgramCounter,
            script,
            Some(pc),
            "program counter falls inside an instruction",
        ));
    };

    file.instructions().get(instruction_index).ok_or_else(|| {
        BootstrapError::new(
            BootstrapErrorKind::InvalidProgramCounter,
            script,
            Some(pc),
            "instruction index out of range",
        )
    })
}

/// Returns the value left by `BRK`, defaulting to integer zero on empty stack.
fn final_block_value(state: &mut VmState<'_>) -> Value {
    state.stack.pop().unwrap_or(Value::Int { value: 0 })
}

/// Applies unary numeric minus and pushes the result.
fn execute_minus(script: &str, state: &mut VmState<'_>, pc: usize) -> Result<(), BootstrapError> {
    let value = state.pop(script, pc)?;
    let negated = match value {
        Value::Int { value } => Value::Int {
            value: value.wrapping_neg(),
        },
        Value::Float { value } => Value::Float { value: -value },
        Value::Unit => {
            return Err(BootstrapError::new(
                BootstrapErrorKind::UnitUsedAsValue,
                script,
                Some(pc),
                "MINUS received a callback unit value",
            ));
        }
        other => {
            return Err(BootstrapError::new(
                BootstrapErrorKind::TypeMismatch,
                script,
                Some(pc),
                format!("MINUS does not accept {}", other.kind_name()),
            ));
        }
    };

    state.push(negated, script, pc)
}

/// Evaluates CALL arguments, invokes the recording host and pushes the unit result.
fn execute_call(
    script: &str,
    pc: usize,
    instruction: &Instruction<'_>,
    file: &QvmFile<'_>,
    index: &HashMap<usize, usize>,
    state: &mut VmState<'_>,
    depth: usize,
) -> Result<usize, BootstrapError> {
    let target = state.pop(script, pc)?;
    let name = callable_name(target, script, pc)?;
    let (arg_addresses, next_pc) = match instruction.operand() {
        Operand::Call { arg_addresses, .. } => (arg_addresses, instruction.next_pc()),
        _ => {
            return Err(BootstrapError::new(
                BootstrapErrorKind::TypeMismatch,
                script,
                Some(pc),
                "CALL lacks decoded argument addresses",
            ));
        }
    };
    let mut arguments = Vec::with_capacity(arg_addresses.len());

    for address in arg_addresses {
        let argument = execute_block(script, file, index, state, *address as usize, depth + 1)?;

        arguments.push(argument);
    }

    state.host.invoke(script, pc, &name, arguments)?;
    state.push(Value::Unit, script, pc)?;

    Ok(next_pc)
}
