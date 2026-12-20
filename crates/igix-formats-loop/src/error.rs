//! Error classification for LOOP texture parsing.

use std::fmt;

/// Kind of LOOP texture validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopErrorKind {
    /// Input is shorter than the required header bytes.
    TooShort,

    /// File magic is not `LOOP`.
    BadMagic,

    /// Version number is not supported by this crate.
    UnsupportedVersion,

    /// Fixed header fields failed consistency checks.
    InvalidHeader,

    /// Texture pixel format is unsupported for the container or path.
    UnsupportedFormat,

    /// Width or height is zero or duplicate dimension fields disagree.
    InvalidDimensions,

    /// Declared pixel or mip payload does not fit the input.
    InvalidPayloadSize,

    /// Version 67 mip-chain payload is smaller than the required chain.
    InvalidMipChain,

    /// Terrain block table or trailer offset is invalid.
    InvalidBlockTable,

    /// One terrain block record or pixel region is invalid.
    InvalidBlockData,

    /// Embedded terrain trailer header is invalid.
    InvalidTrailer,

    /// Sprite surface table or optional layout offset is invalid.
    InvalidSpriteTable,

    /// Paletted sprite decoding is not supported yet.
    UnsupportedPalette,
}

impl fmt::Display for LoopErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooShort => "input shorter than header",
            Self::BadMagic => "bad LOOP magic",
            Self::UnsupportedVersion => "unsupported LOOP version",
            Self::InvalidHeader => "invalid LOOP header",
            Self::UnsupportedFormat => "unsupported texture format",
            Self::InvalidDimensions => "invalid texture dimensions",
            Self::InvalidPayloadSize => "invalid pixel payload size",
            Self::InvalidMipChain => "invalid mip chain payload",
            Self::InvalidBlockTable => "invalid terrain block table",
            Self::InvalidBlockData => "invalid terrain block data",
            Self::InvalidTrailer => "invalid terrain trailer",
            Self::InvalidSpriteTable => "invalid sprite surface table",
            Self::UnsupportedPalette => "paletted sprite is unsupported",
        };

        formatter.write_str(text)
    }
}

/// LOOP texture parse failure with a byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopError {
    /// Classification of the failure.
    kind: LoopErrorKind,

    /// Byte offset in the input where validation failed.
    offset: usize,
}

impl LoopError {
    /// Creates a LOOP error for one kind and input offset.
    pub(crate) fn new(kind: LoopErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Creates an error for an unsupported version word at header offset four.
    pub(crate) fn unsupported_version() -> Self {
        Self::new(LoopErrorKind::UnsupportedVersion, 4)
    }

    /// Creates a payload-size error at one header or record offset.
    pub(crate) fn invalid_payload(offset: usize) -> Self {
        Self::new(LoopErrorKind::InvalidPayloadSize, offset)
    }

    /// Creates an unsupported-format error at one header or record offset.
    pub(crate) fn unsupported_format(offset: usize) -> Self {
        Self::new(LoopErrorKind::UnsupportedFormat, offset)
    }

    /// Creates an invalid-dimensions error at one header or record offset.
    pub(crate) fn invalid_dimensions(offset: usize) -> Self {
        Self::new(LoopErrorKind::InvalidDimensions, offset)
    }

    /// Returns the failure classification.
    #[must_use]
    pub fn kind(&self) -> LoopErrorKind {
        self.kind
    }

    /// Returns the byte offset where validation failed.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for LoopError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "LOOP {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for LoopError {}
