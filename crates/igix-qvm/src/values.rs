//! Instruction operand interpretation into typed bootstrap values.

use igix_formats_qvm::{Instruction, Opcode, Operand};

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::value::Value;

/// Reports whether an opcode pushes a fixed literal without other effects.
pub(crate) fn is_literal_push(opcode: Opcode) -> bool {
    matches!(
        opcode,
        Opcode::Push
            | Opcode::PushB
            | Opcode::PushW
            | Opcode::PushF
            | Opcode::PushA
            | Opcode::PushS
            | Opcode::PushI
            | Opcode::PushSi
            | Opcode::PushSiB
            | Opcode::PushSiW
            | Opcode::PushIi
            | Opcode::PushIiB
            | Opcode::PushIiW
            | Opcode::PushZero
            | Opcode::PushOne
            | Opcode::PushM
    )
}

impl Value {
    /// Decodes a literal push operand into its runtime value.
    pub(crate) fn pushed_value(
        instruction: &Instruction<'_>,
        script: &str,
        pc: usize,
    ) -> Result<Self, BootstrapError> {
        if let Some(value) = small_push_value(instruction.opcode()) {
            return Ok(value);
        }

        let value = match instruction.operand() {
            Operand::Push { value } => Value::Int {
                value: *value as i32,
            },
            Operand::PushByte { value } => Value::Int {
                value: i32::from(*value),
            },
            Operand::PushWord { value } => Value::Int {
                value: i32::from(*value),
            },
            Operand::PushFloat { value, .. } => Value::Float { value: *value },
            Operand::PushAddress { value } => Value::Int {
                value: *value as i32,
            },
            Operand::InlineString { text } | Operand::StringIndex { text, .. } => {
                Value::String { text: text.clone() }
            }
            Operand::InlineIdentifier { text } | Operand::IdentifierIndex { text, .. } => {
                Value::Identifier { name: text.clone() }
            }
            Operand::None
            | Operand::Branch { .. }
            | Operand::Call { .. }
            | Operand::Block { .. } => {
                return Err(BootstrapError::type_mismatch(
                    script,
                    Some(pc),
                    format!(
                        "opcode {} has no literal operand",
                        instruction.opcode().name()
                    ),
                ));
            }
        };

        Ok(value)
    }
}

/// Maps operand-free small constant opcodes to their integer values.
fn small_push_value(opcode: Opcode) -> Option<Value> {
    match opcode {
        Opcode::PushZero => Some(Value::int(0)),
        Opcode::PushOne => Some(Value::int(1)),
        Opcode::PushM => Some(Value::int(-1)),
        _ => None,
    }
}

/// Resolves a `BRA` target from the decoded branch operand.
pub(crate) fn branch_target(
    instruction: &Instruction<'_>,
    script: &str,
    pc: usize,
) -> Result<usize, BootstrapError> {
    match instruction.operand() {
        Operand::Branch { target, .. } => Ok(*target),
        _ => Err(BootstrapError::type_mismatch(
            script,
            Some(pc),
            "BRA lacks a decoded branch target",
        )),
    }
}

impl Value {
    /// Extracts a callable name from a string or identifier symbol value.
    pub(crate) fn callable_name(self, script: &str, pc: usize) -> Result<String, BootstrapError> {
        match self {
            Value::String { text } => Ok(text),
            Value::Identifier { name } => Ok(name),
            Value::Unit => Err(BootstrapError::new(
                BootstrapErrorKind::UnitUsedAsValue,
                script,
                Some(pc),
                "CALL target was a callback unit return",
            )),
            other => Err(BootstrapError::new(
                BootstrapErrorKind::CallTargetNotCallable,
                script,
                Some(pc),
                format!("CALL target has type {}", other.kind_name()),
            )),
        }
    }
}
