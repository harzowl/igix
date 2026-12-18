//! Parsed QVM v8 file exposing header, tables, code and instructions.

use crate::decode::decode_instructions;
use crate::error::QvmError;
use crate::header::{HEADER_SIZE, QvmHeader, QvmTable};
use crate::instruction::Instruction;

/// Parsed QVM v8 script borrowing code and input bytes from the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct QvmFile<'a> {
    /// Complete original input bytes.
    bytes: &'a [u8],

    /// Validated fifteen-word header.
    header: QvmHeader,

    /// Identifier/symbol table 1.
    identifiers: QvmTable,

    /// String-literal table 2.
    strings: QvmTable,

    /// Decoded instruction stream borrowing the code section.
    instructions: Vec<Instruction<'a>>,

    /// Code section bytes borrowed directly from the input.
    code: &'a [u8],

    /// Bytes after the declared code section when present.
    trailing: &'a [u8],
}

impl<'a> QvmFile<'a> {
    /// Parses the header, both tables and code, and decodes every instruction.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, QvmError> {
        let header = QvmHeader::parse(bytes)?;
        let identifiers = QvmTable::parse(
            bytes,
            header.identifier_table_offset(),
            header.identifier_data_offset(),
            header.identifier_table_byte_len(),
            header.identifier_data_byte_len(),
        )?;
        let strings = QvmTable::parse(
            bytes,
            header.string_table_offset(),
            header.string_data_offset(),
            header.string_table_byte_len(),
            header.string_data_byte_len(),
        )?;
        let code_start = header.code_offset();
        let code_end = code_start + header.code_size();
        let code = &bytes[code_start..code_end];
        let instructions = decode_instructions(code, code_start, &identifiers, &strings)?;

        Ok(Self {
            bytes,
            header,
            identifiers,
            strings,
            instructions,
            code,
            trailing: &bytes[code_end..],
        })
    }

    /// Returns the complete original QVM input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the raw 60-byte header slice.
    #[must_use]
    pub fn header_bytes(&self) -> &'a [u8] {
        &self.bytes[..HEADER_SIZE]
    }

    /// Returns the validated QVM header words and accessors.
    #[must_use]
    pub fn header(&self) -> &QvmHeader {
        &self.header
    }

    /// Returns the identifier/symbol offset table.
    #[must_use]
    pub fn identifiers(&self) -> &QvmTable {
        &self.identifiers
    }

    /// Returns the string-literal offset table.
    #[must_use]
    pub fn strings(&self) -> &QvmTable {
        &self.strings
    }

    /// Returns the code slice selected by header offset and length.
    #[must_use]
    pub fn code(&self) -> &'a [u8] {
        self.code
    }

    /// Returns bytes after the declared code section, preserved unchanged.
    #[must_use]
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }

    /// Returns all decoded instructions in code order.
    #[must_use]
    pub fn instructions(&self) -> &[Instruction<'a>] {
        &self.instructions
    }

    /// Renders one disassembly line per decoded instruction.
    #[must_use]
    pub fn disassembly(&self) -> Vec<String> {
        self.instructions.iter().map(ToString::to_string).collect()
    }
}
