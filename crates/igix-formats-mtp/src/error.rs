//! Structured failure classification for FORM/MTP package parsing.

use std::fmt;

/// Category of FORM/MTP container or mapping validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtpErrorKind {
    /// Fewer than twelve bytes were supplied for the FORM header.
    TooShort,

    /// The root magic is not `FORM`.
    BadMagic,

    /// The declared root size is below the form word or exceeds the input.
    InvalidRootSize,

    /// The root form word is not `MTP `.
    BadFormType,

    /// The FORM root has unconsumed bytes after its declared region.
    TrailingRootData,

    /// A chunk header does not fit inside the FORM region.
    InvalidChunkHeader,

    /// A chunk payload or its even-size padding extends past the FORM region.
    InvalidChunkBounds,

    /// A required MTP chunk is absent.
    MissingChunk,

    /// A required MTP chunk occurs more than once.
    DuplicateChunk,

    /// A count-prefixed payload is too short to hold its declared count.
    InvalidListHeader,

    /// A counted name has no terminating NUL byte inside the payload.
    MissingTerminator,

    /// A counted name is empty before its NUL terminator.
    EmptyName,

    /// A counted name is not valid UTF-8.
    InvalidUtf8,

    /// Bytes after the counted names are nonzero garbage rather than zero padding.
    InvalidListPadding,

    /// The VNAM offset table does not match the cumulative record layout.
    InvalidVnamTable,

    /// An INST record is truncated, malformed, or followed by unread bytes.
    InvalidInstance,

    /// An INST model index falls outside the MODS table.
    InvalidModelIndex,

    /// An INST material slot falls outside the GTT material table.
    InvalidMaterialIndex,

    /// A GTT texture index falls outside the TEXF name table.
    InvalidTextureIndex,

    /// A GTT palette index is negative other than `-1` or exceeds PALF.
    InvalidPaletteIndex,

    /// The PALF chunk is too short to contain its count word.
    InvalidPaletteTable,
}

impl fmt::Display for MtpErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooShort => "input shorter than FORM header",
            Self::BadMagic => "bad FORM magic",
            Self::InvalidRootSize => "invalid FORM root size",
            Self::BadFormType => "unexpected FORM type",
            Self::TrailingRootData => "bytes after FORM root",
            Self::InvalidChunkHeader => "truncated FORM chunk header",
            Self::InvalidChunkBounds => "FORM chunk outside root bounds",
            Self::MissingChunk => "missing required MTP chunk",
            Self::DuplicateChunk => "duplicate required MTP chunk",
            Self::InvalidListHeader => "invalid count-prefixed MTP payload",
            Self::MissingTerminator => "name has no NUL terminator",
            Self::EmptyName => "empty name entry",
            Self::InvalidUtf8 => "name is not valid UTF-8",
            Self::InvalidListPadding => "nonzero bytes after counted names",
            Self::InvalidVnamTable => "invalid VNAM offset table",
            Self::InvalidInstance => "invalid INST record",
            Self::InvalidModelIndex => "model index outside MODS table",
            Self::InvalidMaterialIndex => "material index outside GTT table",
            Self::InvalidTextureIndex => "texture index outside TEXF table",
            Self::InvalidPaletteIndex => "palette index outside PALF table",
            Self::InvalidPaletteTable => "truncated PALF chunk",
        };

        formatter.write_str(text)
    }
}

/// FORM/MTP parse failure with a category and input byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtpError {
    /// Failure category.
    kind: MtpErrorKind,

    /// Zero-based byte offset in the supplied input.
    offset: usize,
}

impl MtpError {
    /// Constructs an error at a byte offset inside the supplied input.
    pub(crate) fn new(kind: MtpErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Creates an error for an invalid count-prefixed payload at one offset.
    pub(crate) fn invalid_list_header(offset: usize) -> Self {
        Self::new(MtpErrorKind::InvalidListHeader, offset)
    }

    /// Creates an error for an invalid VNAM table entry at one offset.
    pub(crate) fn invalid_vnam_table(offset: usize) -> Self {
        Self::new(MtpErrorKind::InvalidVnamTable, offset)
    }

    /// Reports which validation rule rejected the input.
    #[must_use]
    pub fn kind(&self) -> MtpErrorKind {
        self.kind
    }

    /// Reports where in the input validation stopped.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for MtpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "MTP {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for MtpError {}
