//! Error classification for ILFF container parsing.

use std::fmt;

/// Kind of ILFF container validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IlffErrorKind {
    /// Input is shorter than the 20-byte root header.
    TooShort,

    /// Root magic is not `ILFF`.
    BadMagic,

    /// Root size is below the header size or exceeds the input.
    InvalidRootSize,

    /// Root or chunk alignment is not a nonzero power of two.
    InvalidAlignment,

    /// Root form is neither `IRES` nor `FONT`.
    UnsupportedForm,

    /// Chunk header extends beyond the root region.
    InvalidChunkHeader,

    /// Chunk payload extends beyond the root region.
    InvalidPayloadBounds,

    /// Chunk next offset points backwards, into its payload, or past the root.
    InvalidNextOffset,

    /// Chunk chain exceeds the defensive chunk-count ceiling.
    TooManyChunks,
}

impl fmt::Display for IlffErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooShort => "input shorter than root header",
            Self::BadMagic => "bad ILFF magic",
            Self::InvalidRootSize => "invalid root size",
            Self::InvalidAlignment => "invalid alignment",
            Self::UnsupportedForm => "unsupported root form",
            Self::InvalidChunkHeader => "truncated chunk header",
            Self::InvalidPayloadBounds => "chunk payload outside root bounds",
            Self::InvalidNextOffset => "invalid chunk next offset",
            Self::TooManyChunks => "too many chunks",
        };

        formatter.write_str(text)
    }
}

/// ILFF container parse failure with a byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IlffError {
    /// Classification of the failure.
    kind: IlffErrorKind,

    /// Byte offset in the input where validation failed.
    offset: usize,
}

impl IlffError {
    /// Creates an error for one kind and input offset.
    pub(crate) fn new(kind: IlffErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Returns the failure classification.
    #[must_use]
    pub fn kind(&self) -> IlffErrorKind {
        self.kind
    }

    /// Returns the byte offset where validation failed.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for IlffError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ILFF {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for IlffError {}
