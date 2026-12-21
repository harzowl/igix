//! Byte-level QVM instruction decoding and operand range validation.

use igix_core::{read_u16_le, read_u32_le};

use crate::error::{QvmError, QvmErrorKind};
use crate::header::QvmTable;
use crate::instruction::{Instruction, Operand};
use crate::opcode::Opcode;
use crate::text::decode_latin_text;

/// Maximum CALL argument table size accepted during defensive decoding.
const MAX_CALL_ARGUMENTS: u32 = 0x1_0000;

/// Wraps one decoded operand and encoded length as a successful decode result.
fn decoded(operand: Operand, length: usize) -> Result<DecodedOperand, QvmError> {
    Ok(DecodedOperand { operand, length })
}

/// One decoded operand paired with the instruction's encoded byte length.
struct DecodedOperand {
    /// Decoded operand payload for the instruction.
    operand: Operand,

    /// Total instruction length in bytes from opcode through operands.
    length: usize,
}

/// Validated indexed table operand and its encoded byte length.
struct IndexedOperand {
    /// Table index zero-extended from the encoded operand width.
    index: u32,

    /// Total instruction length in bytes from opcode through the index.
    length: usize,
}

/// Shared code and table context used while decoding one script.
struct DecodeContext<'a, 'b> {
    /// Borrowed code section bytes.
    code: &'a [u8],

    /// Absolute file offset of the code section start.
    code_offset: usize,

    /// Identifier table for indexed identifier operands.
    identifiers: &'b QvmTable,

    /// String table for indexed string operands.
    strings: &'b QvmTable,
}

impl DecodeContext<'_, '_> {
    /// Builds a structured error at the absolute offset for one code position.
    fn error(&self, kind: QvmErrorKind, position: usize) -> QvmError {
        QvmError::new(kind, self.code_offset + position)
    }

    /// Reads a little-endian `u32` operand or maps absence to a chosen error kind.
    fn read_u32(
        &self,
        offset: usize,
        instruction_pc: usize,
        kind: QvmErrorKind,
    ) -> Result<u32, QvmError> {
        read_u32_le(self.code, offset).ok_or_else(|| self.error(kind, instruction_pc))
    }

    /// Reads a little-endian `u16` operand or reports a truncated instruction.
    fn read_u16(&self, offset: usize, instruction_pc: usize) -> Result<u16, QvmError> {
        read_u16_le(self.code, offset)
            .ok_or_else(|| self.error(QvmErrorKind::TruncatedInstruction, instruction_pc))
    }

    /// Reads one operand byte or reports a truncated instruction.
    fn read_byte(&self, offset: usize, instruction_pc: usize) -> Result<u8, QvmError> {
        self.code
            .get(offset)
            .copied()
            .ok_or_else(|| self.error(QvmErrorKind::TruncatedInstruction, instruction_pc))
    }
}

impl<'a> Instruction<'a> {
    /// Decodes every instruction in the code slice without executing it.
    pub(crate) fn decode_all(
        code: &'a [u8],
        code_offset: usize,
        identifiers: &QvmTable,
        strings: &QvmTable,
    ) -> Result<Vec<Self>, QvmError> {
        let context = DecodeContext {
            code,
            code_offset,
            identifiers,
            strings,
        };
        let mut instructions = Vec::new();
        let mut pc = 0_usize;

        while pc < code.len() {
            let instruction = decode_instruction(&context, pc)?;

            pc = instruction.next_pc();
            instructions.push(instruction);
        }

        Ok(instructions)
    }
}

/// Decodes one instruction at a code-relative offset.
fn decode_instruction<'a>(
    context: &DecodeContext<'a, '_>,
    pc: usize,
) -> Result<Instruction<'a>, QvmError> {
    let byte = context.read_byte(pc, pc)?;
    let opcode = Opcode::from_byte(byte)
        .ok_or_else(|| context.error(QvmErrorKind::UnsupportedOpcode, pc))?;
    let decoded = if is_no_operand(opcode) {
        DecodedOperand {
            operand: Operand::None,
            length: 1,
        }
    } else {
        decode_operand(opcode, context, pc)?
    };
    let raw = context
        .code
        .get(pc..pc + decoded.length)
        .ok_or_else(|| context.error(QvmErrorKind::TruncatedInstruction, pc))?;

    Ok(Instruction::from_parts(pc, opcode, decoded.operand, raw))
}

/// Reports whether an opcode has no trailing operand bytes.
fn is_no_operand(opcode: Opcode) -> bool {
    matches!(
        opcode,
        Opcode::Brk
            | Opcode::Nop
            | Opcode::PushZero
            | Opcode::PushOne
            | Opcode::PushM
            | Opcode::Pop
            | Opcode::Ret
            | Opcode::Add
            | Opcode::Sub
            | Opcode::Mul
            | Opcode::Div
            | Opcode::Shl
            | Opcode::Shr
            | Opcode::And
            | Opcode::Or
            | Opcode::Xor
            | Opcode::Land
            | Opcode::Lor
            | Opcode::Eq
            | Opcode::Ne
            | Opcode::Lt
            | Opcode::Le
            | Opcode::Gt
            | Opcode::Ge
            | Opcode::Assign
            | Opcode::Plus
            | Opcode::Minus
            | Opcode::Inv
            | Opcode::Not
    )
}

/// Dispatches an opcode that carries operands to the matching decoder.
fn decode_operand(
    opcode: Opcode,
    context: &DecodeContext<'_, '_>,
    pc: usize,
) -> Result<DecodedOperand, QvmError> {
    match opcode {
        Opcode::Push | Opcode::PushB | Opcode::PushW | Opcode::PushF | Opcode::PushA => {
            decode_scalar_push(context, opcode, pc)
        }
        Opcode::PushS | Opcode::PushI => decode_inline_text(context, opcode, pc),
        Opcode::PushSi
        | Opcode::PushSiB
        | Opcode::PushSiW
        | Opcode::PushIi
        | Opcode::PushIiB
        | Opcode::PushIiW => decode_indexed_text(context, opcode, pc),
        Opcode::Bra | Opcode::Bf | Opcode::Bt | Opcode::Jsr => decode_branch(context, pc),
        Opcode::Call => decode_call(context, pc),
        Opcode::Blk => decode_block(context, pc),
        _ => Err(context.error(QvmErrorKind::UnsupportedOpcode, pc)),
    }
}

/// Decodes PUSH, PUSHB, PUSHW, PUSHF and PUSHA scalar immediates.
fn decode_scalar_push(
    context: &DecodeContext<'_, '_>,
    opcode: Opcode,
    pc: usize,
) -> Result<DecodedOperand, QvmError> {
    match opcode {
        Opcode::Push => decoded(
            Operand::Push {
                value: context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)?,
            },
            5,
        ),
        Opcode::PushB => decoded(
            Operand::PushByte {
                value: context.read_byte(pc + 1, pc)? as i8,
            },
            2,
        ),
        Opcode::PushW => decoded(
            Operand::PushWord {
                value: context.read_u16(pc + 1, pc)? as i16,
            },
            3,
        ),
        Opcode::PushF => {
            let bits = context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)?;

            decoded(
                Operand::PushFloat {
                    bits,
                    value: f32::from_bits(bits),
                },
                5,
            )
        }
        Opcode::PushA => decoded(
            Operand::PushAddress {
                value: context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)?,
            },
            5,
        ),
        _ => Err(context.error(QvmErrorKind::UnsupportedOpcode, pc)),
    }
}

/// Decodes inline PUSHS and PUSHI NUL-terminated operands.
fn decode_inline_text(
    context: &DecodeContext<'_, '_>,
    opcode: Opcode,
    pc: usize,
) -> Result<DecodedOperand, QvmError> {
    let start = pc + 1;
    let terminator = context
        .code
        .get(start..)
        .and_then(|rest| rest.iter().position(|byte| *byte == 0))
        .ok_or_else(|| context.error(QvmErrorKind::UnterminatedStringOperand, pc))?;
    let text = decode_latin_text(&context.code[start..start + terminator]);
    let length = terminator + 2;

    if opcode == Opcode::PushS {
        Ok(DecodedOperand {
            operand: Operand::InlineString { text },
            length,
        })
    } else {
        Ok(DecodedOperand {
            operand: Operand::InlineIdentifier { text },
            length,
        })
    }
}

/// Decodes indexed string and identifier table operands.
fn decode_indexed_text(
    context: &DecodeContext<'_, '_>,
    opcode: Opcode,
    pc: usize,
) -> Result<DecodedOperand, QvmError> {
    let decoded = match opcode {
        Opcode::PushSi | Opcode::PushIi => IndexedOperand {
            index: context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)?,
            length: 5,
        },
        Opcode::PushSiB | Opcode::PushIiB => IndexedOperand {
            index: u32::from(context.read_byte(pc + 1, pc)?),
            length: 2,
        },
        Opcode::PushSiW | Opcode::PushIiW => IndexedOperand {
            index: u32::from(context.read_u16(pc + 1, pc)?),
            length: 3,
        },
        _ => return Err(context.error(QvmErrorKind::UnsupportedOpcode, pc)),
    };
    let index = decoded.index;
    let length = decoded.length;
    let is_identifier = matches!(opcode, Opcode::PushIi | Opcode::PushIiB | Opcode::PushIiW);
    let table = if is_identifier {
        context.identifiers
    } else {
        context.strings
    };
    let text = table
        .get(index as usize)
        .ok_or_else(|| context.error(QvmErrorKind::TableIndexOutOfRange, pc))?
        .to_owned();

    if is_identifier {
        Ok(DecodedOperand {
            operand: Operand::IdentifierIndex { index, text },
            length,
        })
    } else {
        Ok(DecodedOperand {
            operand: Operand::StringIndex { index, text },
            length,
        })
    }
}

/// Decodes a relative branch displacement and validates its target.
fn decode_branch(context: &DecodeContext<'_, '_>, pc: usize) -> Result<DecodedOperand, QvmError> {
    let displacement = context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)? as i32;
    let next_pc =
        i64::try_from(pc + 5).map_err(|_| context.error(QvmErrorKind::InvalidBranchTarget, pc))?;
    let target = next_pc
        .checked_add(i64::from(displacement))
        .filter(|value| *value >= 0 && *value <= context.code.len() as i64)
        .ok_or_else(|| context.error(QvmErrorKind::InvalidBranchTarget, pc))?;
    let target = usize::try_from(target)
        .map_err(|_| context.error(QvmErrorKind::InvalidBranchTarget, pc))?;

    Ok(DecodedOperand {
        operand: Operand::Branch {
            displacement,
            target,
        },
        length: 5,
    })
}

/// Decodes the CALL argument count and validates every argument address.
fn decode_call(context: &DecodeContext<'_, '_>, pc: usize) -> Result<DecodedOperand, QvmError> {
    let arg_count = context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedCallTable)?;

    if arg_count > MAX_CALL_ARGUMENTS {
        return Err(context.error(QvmErrorKind::InvalidCallArgumentCount, pc));
    }

    let count = arg_count as usize;
    let extra = count
        .checked_mul(4)
        .and_then(|value| value.checked_add(5))
        .ok_or_else(|| context.error(QvmErrorKind::InvalidCallArgumentCount, pc))?;

    if pc
        .checked_add(extra)
        .is_none_or(|end| end > context.code.len())
    {
        return Err(context.error(QvmErrorKind::TruncatedCallTable, pc));
    }

    let mut arg_addresses = Vec::with_capacity(count);

    for index in 0..count {
        let address_offset = pc + 5 + index * 4;
        let address = context.read_u32(address_offset, pc, QvmErrorKind::TruncatedCallTable)?;

        if address as usize >= context.code.len() {
            return Err(context.error(QvmErrorKind::CallArgumentOutOfRange, address_offset));
        }

        arg_addresses.push(address);
    }

    Ok(DecodedOperand {
        operand: Operand::Call {
            arg_count,
            arg_addresses,
        },
        length: extra,
    })
}

/// Decodes a BLK length-prefixed raw payload and validates code bounds.
fn decode_block(context: &DecodeContext<'_, '_>, pc: usize) -> Result<DecodedOperand, QvmError> {
    let payload_length = context.read_u32(pc + 1, pc, QvmErrorKind::TruncatedInstruction)?;
    let length = usize::try_from(payload_length)
        .ok()
        .and_then(|value| value.checked_add(5))
        .filter(|total| {
            pc.checked_add(*total)
                .is_some_and(|end| end <= context.code.len())
        })
        .ok_or_else(|| context.error(QvmErrorKind::InvalidBlockLength, pc))?;

    Ok(DecodedOperand {
        operand: Operand::Block { payload_length },
        length,
    })
}
