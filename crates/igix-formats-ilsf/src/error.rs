//! Error classification for ILSF sample parsing and ADPCM decoding.

use std::fmt;

/// Kind of ILSF sample validation or decoding failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IlsfErrorKind {
    /// Input is shorter than the 20-byte ILSF header.
    TooShort,

    /// File magic is not `ILSF`.
    BadMagic,

    /// Storage format code is outside the supported range 0 through 3.
    UnsupportedFormat,

    /// Decoded sample width is not 16-bit PCM.
    UnsupportedBits,

    /// Channel count is neither mono nor stereo.
    InvalidChannels,

    /// Sample rate is zero.
    InvalidSampleRate,

    /// Declared frame count is zero.
    InvalidFrameCount,

    /// Declared audio payload does not fit the input or arithmetic overflows.
    InvalidPayloadSize,

    /// ADPCM decoding ran out of input nibbles before the frame count completed.
    TruncatedAdpcm,
}

impl fmt::Display for IlsfErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooShort => "input shorter than ILSF header",
            Self::BadMagic => "bad ILSF magic",
            Self::UnsupportedFormat => "unsupported ILSF storage format",
            Self::UnsupportedBits => "unsupported ILSF sample width",
            Self::InvalidChannels => "invalid ILSF channel count",
            Self::InvalidSampleRate => "invalid ILSF sample rate",
            Self::InvalidFrameCount => "invalid ILSF frame count",
            Self::InvalidPayloadSize => "invalid ILSF payload size",
            Self::TruncatedAdpcm => "truncated ILSF ADPCM payload",
        };

        formatter.write_str(text)
    }
}

/// ILSF parse or decode failure with an input byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IlsfError {
    /// Failure classification.
    kind: IlsfErrorKind,

    /// Byte offset in the input where validation failed.
    offset: usize,
}

impl IlsfError {
    /// Creates an ILSF error for one kind and input offset.
    pub(crate) fn new(kind: IlsfErrorKind, offset: usize) -> Self {
        Self { kind, offset }
    }

    /// Creates an ILSF error anchored at the start of the input.
    pub(crate) fn at_start(kind: IlsfErrorKind) -> Self {
        Self::new(kind, 0)
    }

    /// Creates an ILSF error for a payload-size mismatch at one offset.
    pub(crate) fn invalid_payload(offset: usize) -> Self {
        Self::new(IlsfErrorKind::InvalidPayloadSize, offset)
    }

    /// Returns the failure classification.
    #[must_use]
    pub fn kind(&self) -> IlsfErrorKind {
        self.kind
    }

    /// Returns the input byte offset where validation failed.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for IlsfError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ILSF {} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for IlsfError {}
