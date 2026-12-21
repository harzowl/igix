//! Decoded QVM instructions, operand values and disassembly formatting.

use std::fmt;

use crate::opcode::Opcode;

/// Decoded operand payload belonging to one QVM instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    /// Opcode consumes no operand bytes.
    None,

    /// Raw unsigned 32-bit PUSH immediate.
    Push {
        /// Little-endian 32-bit immediate word.
        value: u32,
    },

    /// Signed 8-bit PUSHB immediate.
    PushByte {
        /// Sign-extended byte immediate.
        value: i8,
    },

    /// Signed 16-bit PUSHW immediate.
    PushWord {
        /// Sign-extended 16-bit immediate.
        value: i16,
    },

    /// Raw float32 bits pushed by PUSHF.
    PushFloat {
        /// Original little-endian IEEE-754 bits.
        bits: u32,

        /// Float value reconstructed from those bits.
        value: f32,
    },

    /// Raw 32-bit address-like value pushed by PUSHA.
    PushAddress {
        /// Little-endian word supplied to the address-like push.
        value: u32,
    },

    /// Inline NUL-terminated string literal from PUSHS.
    InlineString {
        /// Latin-1 decoded inline text without the terminator.
        text: String,
    },

    /// Inline NUL-terminated identifier name from PUSHI.
    InlineIdentifier {
        /// Latin-1 decoded inline identifier without the terminator.
        text: String,
    },

    /// String-table index resolved by PUSHSI/B/W.
    StringIndex {
        /// Stored table index zero-extended from 8, 16 or 32 bits.
        index: u32,

        /// Resolved Latin-1 string-table entry.
        text: String,
    },

    /// Identifier-table index resolved by PUSHII/B/W.
    IdentifierIndex {
        /// Stored table index zero-extended from 8, 16 or 32 bits.
        index: u32,

        /// Resolved Latin-1 identifier-table entry.
        text: String,
    },

    /// Signed branch displacement relative to the next instruction.
    Branch {
        /// Signed displacement encoded after the branch opcode.
        displacement: i32,

        /// Absolute code-relative target position after validation.
        target: usize,
    },

    /// CALL argument address table.
    Call {
        /// Number of declared argument block addresses.
        arg_count: u32,

        /// Code-relative argument block addresses in table order.
        arg_addresses: Vec<u32>,
    },

    /// Length-prefixed raw BLK payload.
    Block {
        /// Declared payload byte count following the four-byte length.
        payload_length: u32,
    },
}

/// One decoded instruction borrowing its original code bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction<'a> {
    /// Code-relative byte offset of the instruction opcode.
    pc: usize,

    /// Original bytes spanning opcode, operands and any BLK payload.
    raw: &'a [u8],

    /// Decoded opcode byte.
    opcode: Opcode,

    /// Decoded operand details for this opcode.
    operand: Operand,
}

impl<'a> Instruction<'a> {
    /// Builds an instruction from validated decode outputs.
    pub(crate) fn from_parts(pc: usize, opcode: Opcode, operand: Operand, raw: &'a [u8]) -> Self {
        Self {
            pc,
            raw,
            opcode,
            operand,
        }
    }

    /// Returns the code-relative byte offset of the opcode.
    #[must_use]
    pub fn pc(&self) -> usize {
        self.pc
    }

    /// Returns the decoded opcode.
    #[must_use]
    pub fn opcode(&self) -> Opcode {
        self.opcode
    }

    /// Returns the decoded operand payload.
    #[must_use]
    pub fn operand(&self) -> &Operand {
        &self.operand
    }

    /// Returns the total encoded byte length of the instruction.
    #[must_use]
    pub fn length(&self) -> usize {
        self.raw.len()
    }

    /// Returns the original encoded instruction bytes.
    #[must_use]
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// Returns the code-relative offset immediately following this instruction.
    #[must_use]
    pub fn next_pc(&self) -> usize {
        self.pc + self.raw.len()
    }
}

impl fmt::Display for Instruction<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.opcode.name();

        match &self.operand {
            Operand::None => write!(formatter, "{name}"),
            Operand::Push { value } => write!(formatter, "{name} 0x{value:x}"),
            Operand::PushByte { value } => write!(formatter, "{name} {value}"),
            Operand::PushWord { value } => write!(formatter, "{name} {value}"),
            Operand::PushFloat { bits, value } => {
                write!(formatter, "{name} {value} ; bits=0x{bits:08x}")
            }
            Operand::PushAddress { value } => write!(formatter, "{name} 0x{value:x}"),
            Operand::InlineString { text } | Operand::InlineIdentifier { text } => {
                write!(formatter, "{name} {text:?}")
            }
            Operand::StringIndex { index, text } | Operand::IdentifierIndex { index, text } => {
                write!(formatter, "{name} {index} {text:?}")
            }
            Operand::Branch {
                displacement,
                target,
            } => write!(formatter, "{name} 0x{target:x} ; rel={displacement:+}"),
            Operand::Call {
                arg_count,
                arg_addresses,
            } => {
                write!(formatter, "{name} {arg_count} {arg_addresses:?}")
            }
            Operand::Block { payload_length } => write!(formatter, "{name} {payload_length}"),
        }
    }
}
