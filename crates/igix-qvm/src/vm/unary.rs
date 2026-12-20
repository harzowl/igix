//! Unary and assignment QVM scalar operations.

use igix_formats_qvm::Opcode;

use crate::error::BootstrapError;
use crate::host::VmHost;
use crate::value::Value;
use crate::vm::ops::{
    Scalar, binary_type_error, bool_value, fail, resolve_identifier, scalar_value, unit_error,
};
use crate::vm::state::ExecState;

/// Executes unary plus, negation, inversion or logical negation.
pub(crate) fn execute_unary<H: VmHost + ?Sized>(
    host: &mut H,
    exec: &mut ExecState,
    opcode: Opcode,
    script: &str,
    pc: usize,
) -> Result<(), BootstrapError> {
    let value = scalar_value(exec.pop(script, pc)?, script, pc, host)?;
    let result = unary_result(opcode, value, script, pc)?;

    exec.push(result, script, pc)
}

/// Computes one unary operator result.
fn unary_result(
    opcode: Opcode,
    value: Scalar,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    let result = match (opcode, value) {
        (Opcode::Plus, Scalar::Int { value }) => Value::Int { value },
        (Opcode::Minus, Scalar::Int { value }) => Value::Int {
            value: value.wrapping_neg(),
        },
        (Opcode::Inv, Scalar::Int { value }) => Value::Int { value: !value },
        (Opcode::Not, Scalar::Int { value }) => bool_value(value == 0),
        (Opcode::Plus, Scalar::Float { value }) => Value::Float { value },
        (Opcode::Minus, Scalar::Float { value }) => Value::Float { value: -value },
        (Opcode::Not, Scalar::Float { value }) => bool_value(value == 0.0),
        _ => return Err(binary_type_error(opcode, script, pc)),
    };

    Ok(result)
}

/// Executes ASSIGN against a host-provided script symbol.
pub(crate) fn execute_assign<H: VmHost + ?Sized>(
    host: &mut H,
    exec: &mut ExecState,
    script: &str,
    pc: usize,
) -> Result<(), BootstrapError> {
    let value = resolve_assign_value(host, exec.pop(script, pc)?, script, pc)?;
    let name = assign_target(exec.pop(script, pc)?, script, pc)?;
    let stored = host.write_symbol(&name, value)?;

    exec.push(stored, script, pc)
}

/// Resolves the source value of an assignment.
fn resolve_assign_value<H: VmHost + ?Sized>(
    host: &mut H,
    value: Value,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    if matches!(value, Value::Unit) {
        return Err(unit_error(script, pc));
    }

    resolve_identifier(value, script, pc, host)
}

/// Extracts the destination symbol name of an assignment.
fn assign_target(value: Value, script: &str, pc: usize) -> Result<String, BootstrapError> {
    match value {
        Value::Identifier { name } | Value::String { text: name } => Ok(name),
        other => Err(fail(
            crate::error::BootstrapErrorKind::TypeMismatch,
            script,
            pc,
            format!(
                "ASSIGN target must be an identifier, found {}",
                other.kind_name()
            ),
        )),
    }
}
