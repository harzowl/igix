//! Error classification for QVM v8 container and instruction decoding.

use std::fmt;

/// Category of QVM header, table or instruction validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QvmErrorKind {
    /// Input is shorter than the 60-byte QVM header.
    TooShort,

    /// Header magic is not `LOOP`.
    BadMagic,

    /// Header version is not 8.
    UnsupportedVersion,

    /// Header field 2 is not greater than four.
    UnsupportedLayoutField,

    /// A declared section range exceeds the input bytes.
    SectionOutOfBounds,

    /// A non-empty section overlaps the 60-byte header.
    SectionOverlapsHeader,

    /// Two non-empty declared sections overlap each other.
    OverlappingSections,

    /// A table byte length is not a multiple of four.
    InvalidTableAlignment,

    /// A table entry offset points at or past the end of its data block.
    TableOffsetOutOfRange,

    /// A table string has no NUL terminator inside its data block.
    UnterminatedTableString,

    /// The instruction stream contains an unassigned opcode byte.
    UnsupportedOpcode,

    /// Operand bytes required by an instruction run past the code section.
    TruncatedInstruction,

    /// An inline PUSHS/PUSHI string operand has no NUL terminator.
    UnterminatedStringOperand,

    /// An indexed string or identifier operand references a missing table entry.
    TableIndexOutOfRange,

    /// A branch displacement targets before code start or past code end.
    InvalidBranchTarget,

    /// CALL declares more argument addresses than the defensive ceiling.
    InvalidCallArgumentCount,

    /// A CALL argument address table is truncated inside the code section.
    TruncatedCallTable,

    /// A CALL argument address points outside the code section.
    CallArgumentOutOfRange,

    /// A BLK payload length runs past the end of the code section.
    InvalidBlockLength,
}

impl fmt::Display for QvmErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let description = match self {
            Self::TooShort => "QVM input shorter than header",
            Self::BadMagic => "bad QVM magic",
            Self::UnsupportedVersion => "unsupported QVM version",
            Self::UnsupportedLayoutField => "unsupported QVM layout field",
            Self::SectionOutOfBounds => "QVM section outside file",
            Self::SectionOverlapsHeader => "QVM section overlaps header",
            Self::OverlappingSections => "QVM sections overlap",
            Self::InvalidTableAlignment => "QVM table length not four-byte aligned",
            Self::TableOffsetOutOfRange => "QVM table offset outside data block",
            Self::UnterminatedTableString => "QVM table string without terminator",
            Self::UnsupportedOpcode => "unassigned QVM opcode",
            Self::TruncatedInstruction => "truncated QVM instruction",
            Self::UnterminatedStringOperand => "unterminated inline QVM string",
            Self::TableIndexOutOfRange => "QVM table index out of range",
            Self::InvalidBranchTarget => "QVM branch target outside code",
            Self::InvalidCallArgumentCount => "QVM CALL argument count too large",
            Self::TruncatedCallTable => "truncated QVM CALL argument table",
            Self::CallArgumentOutOfRange => "QVM CALL argument address outside code",
            Self::InvalidBlockLength => "QVM BLK payload beyond code",
        };

        formatter.write_str(description)
    }
}

/// QVM parse failure carrying a kind and absolute file byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QvmError {
    /// Validation rule that rejected the script.
    kind: QvmErrorKind,

    /// Zero-based offset in the QVM file where decoding stopped.
    offset: usize,
}

impl QvmError {
    /// Creates a QVM error for one kind and file offset.
    pub(crate) fn new(kind: QvmErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Returns which QVM validation rule failed.
    #[must_use]
    pub fn kind(&self) -> QvmErrorKind {
        self.kind
    }

    /// Returns the absolute byte offset inside the QVM input.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for QvmError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "QVM {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for QvmError {}
