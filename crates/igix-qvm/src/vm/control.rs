//! Instruction dispatch, branching, calls, budgets and block helpers.

use igix_formats_qvm::{Instruction, Opcode};

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::VmHost;
use crate::value::Value;
use crate::values::{branch_target, is_literal_push};
use crate::vm::VmProgram;
use crate::vm::ops;
use crate::vm::state::{ExecState, VmArguments};
use crate::vm::unary;

/// Next execution position after one stepped instruction.
pub(crate) enum Step {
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

impl VmProgram<'_, '_> {
    /// Executes one top-level or argument block until its terminating `BRK`.
    pub(crate) fn execute_block<H: VmHost + ?Sized>(
        &self,
        host: &mut H,
        exec: &mut ExecState,
        start_pc: usize,
        depth: usize,
    ) -> Result<Value, BootstrapError> {
        if depth > exec.limits.max_depth {
            return Err(depth_error(self.script, start_pc, exec.limits.max_depth));
        }

        let mut pc = start_pc;

        loop {
            let step = execute_step(self, host, exec, depth, pc)?;

            match step {
                Step::Advance { pc: next_pc } => pc = next_pc,
                Step::Return { value } => return Ok(value),
            }
        }
    }
}

/// Builds one VM failure with script and PC context.
fn fail(
    kind: BootstrapErrorKind,
    program: &VmProgram<'_, '_>,
    pc: usize,
    reason: impl Into<String>,
) -> BootstrapError {
    BootstrapError::new(kind, program.script, Some(pc), reason)
}

/// Builds the depth budget failure diagnostic.
fn depth_error(script: &str, pc: usize, limit: usize) -> BootstrapError {
    BootstrapError::new(
        BootstrapErrorKind::DepthBudgetExceeded,
        script,
        Some(pc),
        format!("block depth exceeds {limit}"),
    )
}

/// Executes one instruction and checks code and instruction budgets.
fn execute_step<H: VmHost + ?Sized>(
    program: &VmProgram<'_, '_>,
    host: &mut H,
    exec: &mut ExecState,
    depth: usize,
    pc: usize,
) -> Result<Step, BootstrapError> {
    check_step_budget(program.script, program.file.code().len(), exec, pc)?;

    let instruction = instruction_at(program, pc)?;
    let opcode = instruction.opcode();

    if is_literal_push(opcode) {
        let value = Value::pushed_value(instruction, program.script, pc)?;

        exec.push(value, program.script, pc)?;

        return Ok(Step::Advance {
            pc: instruction.next_pc(),
        });
    }

    if is_binary_range(opcode) {
        ops::execute_binary(opcode, program.script, pc, host, exec)?;

        return Ok(Step::Advance { pc: pc + 1 });
    }

    if is_unary_range(opcode) {
        unary::execute_unary(host, exec, opcode, program.script, pc)?;

        return Ok(Step::Advance { pc: pc + 1 });
    }

    dispatch_other(instruction, program, host, exec, depth, pc)
}

/// Dispatches opcodes outside the binary/unary arithmetic ranges.
fn dispatch_other<H: VmHost + ?Sized>(
    instruction: &Instruction<'_>,
    program: &VmProgram<'_, '_>,
    host: &mut H,
    exec: &mut ExecState,
    block_depth: usize,
    instruction_pc: usize,
) -> Result<Step, BootstrapError> {
    let script = program.script;
    let pc = instruction_pc;

    match instruction.opcode() {
        Opcode::Brk => Ok(Step::Return {
            value: final_block_value(exec),
        }),
        Opcode::Nop | Opcode::Blk => Ok(Step::Advance {
            pc: instruction.next_pc(),
        }),
        Opcode::Pop => step_pop(script, exec, pc),
        Opcode::Ret => step_return(script, exec, pc),
        Opcode::Bra => step_branch(instruction, script, pc),
        Opcode::Bf | Opcode::Bt => step_conditional(instruction, script, host, exec, pc),
        Opcode::Jsr => step_jump_subroutine(instruction, script, exec, pc),
        Opcode::Call => {
            let next_pc = execute_call(program, host, exec, instruction, pc, block_depth)?;

            Ok(Step::Advance { pc: next_pc })
        }
        Opcode::Assign => step_assign(script, host, exec, pc),
        other => Err(fail(
            BootstrapErrorKind::UnsupportedOpcode,
            program,
            pc,
            format!("opcode {} is not implemented", other.name()),
        )),
    }
}

/// Pops and discards one stack value.
fn step_pop(script: &str, exec: &mut ExecState, pc: usize) -> Result<Step, BootstrapError> {
    exec.pop(script, pc)?;

    Ok(Step::Advance { pc: pc + 1 })
}

/// Executes one ASSIGN instruction.
fn step_assign<H: VmHost + ?Sized>(
    script_path: &str,
    host: &mut H,
    exec: &mut ExecState,
    instruction_pc: usize,
) -> Result<Step, BootstrapError> {
    unary::execute_assign(host, exec, script_path, instruction_pc)?;

    Ok(Step::Advance {
        pc: instruction_pc + 1,
    })
}

/// Reports whether an opcode belongs to the binary arithmetic/logical range.
fn is_binary_range(opcode: Opcode) -> bool {
    let byte = opcode.byte();

    (Opcode::Add.byte()..=Opcode::Ge.byte()).contains(&byte)
}

/// Reports whether an opcode belongs to the unary arithmetic/logical range.
fn is_unary_range(opcode: Opcode) -> bool {
    let byte = opcode.byte();

    (Opcode::Plus.byte()..=Opcode::Not.byte()).contains(&byte)
}

/// Pops a call-stack return address for RET.
fn step_return(script: &str, exec: &mut ExecState, pc: usize) -> Result<Step, BootstrapError> {
    let return_pc = exec.call_stack.pop().ok_or_else(|| {
        BootstrapError::new(
            BootstrapErrorKind::InvalidProgramCounter,
            script,
            Some(pc),
            "RET with empty call stack",
        )
    })?;

    Ok(Step::Advance { pc: return_pc })
}

/// Branches unconditionally to the decoded target.
fn step_branch(
    instruction: &Instruction<'_>,
    script: &str,
    pc: usize,
) -> Result<Step, BootstrapError> {
    Ok(Step::Advance {
        pc: branch_target(instruction, script, pc)?,
    })
}

/// Evaluates BF/BT branch conditions.
fn step_conditional<H: VmHost + ?Sized>(
    instruction: &Instruction<'_>,
    script: &str,
    host: &mut H,
    exec: &mut ExecState,
    pc: usize,
) -> Result<Step, BootstrapError> {
    let target = branch_target(instruction, script, pc)?;
    let value = exec.pop(script, pc)?;
    let condition = ops::truthy_scalar(host, value, script, pc)?;
    let take = if instruction.opcode() == Opcode::Bt {
        condition
    } else {
        !condition
    };

    Ok(Step::Advance {
        pc: if take { target } else { instruction.next_pc() },
    })
}

/// Pushes a return PC for JSR and jumps to its target.
fn step_jump_subroutine(
    instruction: &Instruction<'_>,
    script: &str,
    exec: &mut ExecState,
    pc: usize,
) -> Result<Step, BootstrapError> {
    if exec.call_stack.len() >= exec.limits.max_depth {
        return Err(call_depth_error(script, pc, exec.limits.max_depth));
    }

    let target = branch_target(instruction, script, pc)?;

    exec.call_stack.push(instruction.next_pc());

    Ok(Step::Advance { pc: target })
}

/// Builds a call-depth failure diagnostic.
fn call_depth_error(script: &str, pc: usize, limit: usize) -> BootstrapError {
    BootstrapError::new(
        BootstrapErrorKind::DepthBudgetExceeded,
        script,
        Some(pc),
        format!("call depth exceeds {limit}"),
    )
}

/// Checks code bounds and increments the instruction budget counter.
fn check_step_budget(
    script: &str,
    code_len: usize,
    state: &mut ExecState,
    pc: usize,
) -> Result<(), BootstrapError> {
    if pc >= code_len {
        return Err(pc_error(script, pc, "program counter ran past code end"));
    }

    state.executed += 1;

    if state.executed > state.limits.max_instructions {
        return Err(instruction_budget_error(
            script,
            pc,
            state.limits.max_instructions,
        ));
    }

    Ok(())
}

/// Builds the instruction-budget failure diagnostic.
fn instruction_budget_error(script: &str, pc: usize, limit: usize) -> BootstrapError {
    BootstrapError::new(
        BootstrapErrorKind::InstructionBudgetExceeded,
        script,
        Some(pc),
        format!("instruction budget exceeds {limit}"),
    )
}

/// Finds a decoded instruction starting exactly at a PC.
fn instruction_at<'a, 'file>(
    program: &'file VmProgram<'a, '_>,
    pc: usize,
) -> Result<&'file Instruction<'a>, BootstrapError>
where
    'a: 'file,
{
    let Some(&instruction_index) = program.index.get(&pc) else {
        return Err(pc_error(
            program.script,
            pc,
            "program counter falls inside an instruction",
        ));
    };

    program
        .file
        .instructions()
        .get(instruction_index)
        .ok_or_else(|| pc_error(program.script, pc, "instruction index out of range"))
}

/// Builds a PC-boundary failure diagnostic.
fn pc_error(script: &str, pc: usize, reason: &str) -> BootstrapError {
    BootstrapError::new(
        BootstrapErrorKind::InvalidProgramCounter,
        script,
        Some(pc),
        reason,
    )
}

/// Returns the value left by `BRK`, defaulting to integer zero on empty stack.
fn final_block_value(state: &mut ExecState) -> Value {
    state.stack.pop().unwrap_or(Value::int(0))
}

/// Invokes one native callback with lazy argument access and pushes its result.
fn execute_call<H: VmHost + ?Sized>(
    program: &VmProgram<'_, '_>,
    host: &mut H,
    machine: &mut ExecState,
    instruction: &Instruction<'_>,
    call_pc: usize,
    call_depth: usize,
) -> Result<usize, BootstrapError> {
    let target = machine.pop(program.script, call_pc)?;
    let name = target.callable_name(program.script, call_pc)?;
    let operands = call_operands(instruction, program.script, call_pc)?;
    let base = machine.stack.len();
    let result = invoke_host(
        program,
        host,
        machine,
        &name,
        operands.addresses,
        call_pc,
        call_depth,
    )?;

    machine.stack.truncate(base);
    machine.push(result, program.script, call_pc)?;

    Ok(operands.next_pc)
}

/// Extracted CALL argument addresses and following program counter.
struct CallOperands<'a> {
    /// Code-relative argument block addresses in table order.
    addresses: &'a [u32],

    /// Code-relative position immediately after the CALL instruction.
    next_pc: usize,
}

/// Extracts CALL argument addresses and next PC.
fn call_operands<'a>(
    instruction: &'a Instruction<'_>,
    script: &str,
    pc: usize,
) -> Result<CallOperands<'a>, BootstrapError> {
    let igix_formats_qvm::Operand::Call { arg_addresses, .. } = instruction.operand() else {
        return Err(BootstrapError::type_mismatch(
            script,
            Some(pc),
            "CALL lacks decoded argument addresses",
        ));
    };

    Ok(CallOperands {
        addresses: arg_addresses.as_slice(),
        next_pc: instruction.next_pc(),
    })
}

/// Calls the native host with a fresh lazy argument cursor.
fn invoke_host<H: VmHost + ?Sized>(
    program: &VmProgram<'_, '_>,
    host: &mut H,
    exec: &mut ExecState,
    name: &str,
    arg_addresses: &[u32],
    pc: usize,
    depth: usize,
) -> Result<Value, BootstrapError> {
    let mut arguments = VmArguments::new(program, exec, arg_addresses, depth, pc);

    host.call(program.script, pc, name, &mut arguments)
}
