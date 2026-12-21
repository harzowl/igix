//! Scalar arithmetic, comparison and string operations.

use std::cmp::Ordering;

use igix_formats_qvm::Opcode;

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::VmHost;
use crate::value::Value;
use crate::vm::state::ExecState;

/// One numeric scalar in its original integer or float representation.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Scalar {
    /// Signed integer scalar.
    Int {
        /// Stored integer value.
        value: i32,
    },

    /// Float scalar.
    Float {
        /// Stored float value.
        value: f32,
    },
}

impl Scalar {
    /// Converts this scalar to a float for mixed arithmetic.
    pub(crate) fn as_float(self) -> f32 {
        match self {
            Self::Int { value } => value as f32,
            Self::Float { value } => value,
        }
    }

    /// Converts this scalar to a rounded integer for integer arithmetic.
    pub(crate) fn as_int(self) -> i32 {
        match self {
            Self::Int { value } => value,
            Self::Float { value } => value.round() as i32,
        }
    }

    /// Reports whether this scalar is a float.
    fn is_float(self) -> bool {
        matches!(self, Self::Float { .. })
    }
}

/// Builds a type-mismatch diagnostic with the actual value kind.
fn type_error(script: &str, pc: usize, context: &str, value: &Value) -> BootstrapError {
    BootstrapError::at(
        BootstrapErrorKind::TypeMismatch,
        script,
        pc,
        format!("{context}, found {}", value.kind_name()),
    )
}

impl Value {
    /// Resolves an identifier operand through the host symbol table.
    pub(crate) fn resolve_identifier<H: VmHost + ?Sized>(
        self,
        script: &str,
        pc: usize,
        host: &mut H,
    ) -> Result<Self, BootstrapError> {
        let Value::Identifier { name } = self else {
            return Ok(self);
        };

        host.read_symbol(&name)?.ok_or_else(|| {
            BootstrapError::at(
                BootstrapErrorKind::UnknownSymbol,
                script,
                pc,
                format!("unknown symbol '{name}'"),
            )
        })
    }
}

impl Scalar {
    /// Extracts a numeric scalar and resolves identifiers through the host.
    pub(crate) fn from_value<H: VmHost + ?Sized>(
        value: Value,
        script: &str,
        pc: usize,
        host: &mut H,
    ) -> Result<Self, BootstrapError> {
        match value.resolve_identifier(script, pc, host)? {
            Value::Int { value } => Ok(Scalar::Int { value }),
            Value::Float { value } => Ok(Scalar::Float { value }),
            Value::Bool { value } => Ok(Scalar::Int {
                value: i32::from(value),
            }),
            Value::Unit => Err(BootstrapError::unit_used(script, pc)),
            other => Err(type_error(script, pc, "expected numeric scalar", &other)),
        }
    }
}

impl BootstrapError {
    /// Builds a unit-value misuse diagnostic.
    pub(crate) fn unit_used(script: &str, pc: usize) -> Self {
        Self::at(
            BootstrapErrorKind::UnitUsedAsValue,
            script,
            pc,
            "callback unit value used as a scalar",
        )
    }

    /// Builds a binary-type failure diagnostic.
    pub(crate) fn binary_type(opcode: Opcode, script: &str, pc: usize) -> Self {
        Self::at(
            BootstrapErrorKind::TypeMismatch,
            script,
            pc,
            format!("{} does not accept these operand types", opcode.name()),
        )
    }
}

/// Extracts a truthy scalar for branch conditions.
pub(crate) fn truthy_scalar<H: VmHost + ?Sized>(
    host: &mut H,
    value: Value,
    script: &str,
    pc: usize,
) -> Result<bool, BootstrapError> {
    let truth = match Scalar::from_value(value, script, pc, host)? {
        Scalar::Int { value } => value != 0,
        Scalar::Float { value } => value != 0.0,
    };

    Ok(truth)
}

/// Resolved left and right operands popped for one binary operation.
struct BinaryOperands {
    /// Left operand with identifier symbols resolved.
    left: Value,

    /// Right operand with identifier symbols resolved.
    right: Value,
}

/// Pops two values and resolves identifier symbols.
fn pop_two_values<H: VmHost + ?Sized>(
    host: &mut H,
    exec: &mut ExecState,
    script: &str,
    pc: usize,
) -> Result<BinaryOperands, BootstrapError> {
    let right = exec.pop(script, pc)?;
    let left = exec.pop(script, pc)?;

    let left = left.resolve_identifier(script, pc, host)?;
    let right = right.resolve_identifier(script, pc, host)?;

    Ok(BinaryOperands { left, right })
}

/// Executes one binary operator.
pub(crate) fn execute_binary<H: VmHost + ?Sized>(
    opcode: Opcode,
    script: &str,
    pc: usize,
    host: &mut H,
    exec: &mut ExecState,
) -> Result<(), BootstrapError> {
    let operands = pop_two_values(host, exec, script, pc)?;
    let result = match string_result(opcode, &operands.left, &operands.right, script, pc)? {
        Some(value) => value,
        None => {
            numeric_result_from_values(opcode, operands.left, operands.right, script, pc, host)?
        }
    };

    exec.push(result, script, pc)
}

/// Computes a string result or returns None for numeric operands.
fn string_result(
    opcode: Opcode,
    left: &Value,
    right: &Value,
    script: &str,
    pc: usize,
) -> Result<Option<Value>, BootstrapError> {
    let (Value::String { text: left_text }, Value::String { text: right_text }) = (left, right)
    else {
        if matches!(left, Value::String { .. }) || matches!(right, Value::String { .. }) {
            return mixed_string_operand(opcode, script, pc).map(Some);
        }

        return Ok(None);
    };

    match opcode {
        Opcode::Add => Ok(Some(Value::String {
            text: format!("{left_text}{right_text}"),
        })),
        _ => compare_strings(opcode, left_text, right_text, script, pc).map(Some),
    }
}

/// Handles Eq/Ne for mixed string/non-string or rejects other string uses.
fn mixed_string_operand(opcode: Opcode, script: &str, pc: usize) -> Result<Value, BootstrapError> {
    if matches!(opcode, Opcode::Eq | Opcode::Ne) {
        return Ok(Value::from_flag(opcode == Opcode::Ne));
    }

    Err(BootstrapError::binary_type(opcode, script, pc))
}

/// Compares two strings for supported comparison opcodes.
fn compare_strings(
    opcode: Opcode,
    left: &str,
    right: &str,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    compare_ordering(opcode, left.cmp(right))
        .ok_or_else(|| BootstrapError::binary_type(opcode, script, pc))
}

/// Resolves two operands as scalars and executes the numeric operation.
fn numeric_result_from_values<H: VmHost + ?Sized>(
    opcode: Opcode,
    left: Value,
    right: Value,
    script: &str,
    pc: usize,
    host: &mut H,
) -> Result<Value, BootstrapError> {
    let left_scalar = scalar_operand(left, script, pc, host)?;
    let right_scalar = scalar_operand(right, script, pc, host)?;

    numeric_result(opcode, left_scalar, right_scalar, script, pc)
}

/// Extracts a numeric scalar for a binary operand.
fn scalar_operand<H: VmHost + ?Sized>(
    value: Value,
    script: &str,
    pc: usize,
    host: &mut H,
) -> Result<Scalar, BootstrapError> {
    if matches!(value, Value::String { .. }) {
        return Err(type_error(script, pc, "expected numeric scalar", &value));
    }

    Scalar::from_value(value, script, pc, host)
}

/// Computes logical results or ordering comparisons for numeric operands.
fn compare_numeric(opcode: Opcode, left: f64, right: f64) -> Option<Value> {
    match opcode {
        Opcode::Land => return Some(Value::from_flag(left != 0.0 && right != 0.0)),
        Opcode::Lor => return Some(Value::from_flag(left != 0.0 || right != 0.0)),
        _ => {}
    }

    left.partial_cmp(&right)
        .and_then(|ordering| compare_ordering(opcode, ordering))
}

/// Maps an ordering comparison opcode onto its boolean result.
fn compare_ordering(opcode: Opcode, ordering: Ordering) -> Option<Value> {
    let result = match opcode {
        Opcode::Eq => ordering.is_eq(),
        Opcode::Ne => ordering.is_ne(),
        Opcode::Lt => ordering.is_lt(),
        Opcode::Le => ordering.is_le(),
        Opcode::Gt => ordering.is_gt(),
        Opcode::Ge => ordering.is_ge(),
        _ => return None,
    };

    Some(Value::from_flag(result))
}

/// Dispatches one numeric binary operation.
fn numeric_result(
    opcode: Opcode,
    left: Scalar,
    right: Scalar,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    if let Some(result) = compare_numeric(
        opcode,
        f64::from(left.as_float()),
        f64::from(right.as_float()),
    ) {
        return Ok(result);
    }

    if left.is_float() || right.is_float() {
        return float_arithmetic(opcode, left.as_float(), right.as_float(), script, pc);
    }

    int_operation(opcode, left.as_int(), right.as_int(), script, pc)
}

/// Executes float arithmetic.
fn float_arithmetic(
    opcode: Opcode,
    left: f32,
    right: f32,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    match opcode {
        Opcode::Add => Ok(Value::Float {
            value: left + right,
        }),
        Opcode::Sub => Ok(Value::Float {
            value: left - right,
        }),
        Opcode::Mul => Ok(Value::Float {
            value: left * right,
        }),
        Opcode::Div => float_divide(left, right, script, pc),
        _ => Err(BootstrapError::binary_type(opcode, script, pc)),
    }
}

/// Divides two float values, failing on zero divisor.
fn float_divide(left: f32, right: f32, script: &str, pc: usize) -> Result<Value, BootstrapError> {
    if right == 0.0 {
        return Err(division_error(script, pc, "float division by zero"));
    }

    Ok(Value::Float {
        value: left / right,
    })
}

/// Executes integer arithmetic, bitwise operations and shifts.
fn int_operation(
    opcode: Opcode,
    left: i32,
    right: i32,
    script: &str,
    pc: usize,
) -> Result<Value, BootstrapError> {
    match opcode {
        Opcode::Add => Ok(Value::Int {
            value: left.wrapping_add(right),
        }),
        Opcode::Sub => Ok(Value::Int {
            value: left.wrapping_sub(right),
        }),
        Opcode::Mul => Ok(Value::Int {
            value: left.wrapping_mul(right),
        }),
        Opcode::Div => int_divide(left, right, script, pc),
        Opcode::Shl => Ok(Value::Int {
            value: left.wrapping_shl((right & 0x1f) as u32),
        }),
        Opcode::Shr => Ok(Value::Int {
            value: ((left as u32) >> (right & 0x1f) as u32) as i32,
        }),
        Opcode::And => Ok(Value::Int {
            value: left & right,
        }),
        Opcode::Or => Ok(Value::Int {
            value: left | right,
        }),
        Opcode::Xor => Ok(Value::Int {
            value: left ^ right,
        }),
        _ => Err(BootstrapError::binary_type(opcode, script, pc)),
    }
}

/// Divides two integers, failing on zero divisor.
fn int_divide(left: i32, right: i32, script: &str, pc: usize) -> Result<Value, BootstrapError> {
    if right == 0 {
        return Err(division_error(script, pc, "integer division by zero"));
    }

    Ok(Value::Int {
        value: left.wrapping_div(right),
    })
}

/// Builds a division-by-zero diagnostic.
fn division_error(script: &str, pc: usize, reason: &str) -> BootstrapError {
    BootstrapError::at(BootstrapErrorKind::DivisionByZero, script, pc, reason)
}
