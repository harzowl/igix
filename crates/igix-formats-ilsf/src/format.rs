//! ILSF storage format and codec classification.

/// Decoded sample codec used by an ILSF storage format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleCodec {
    /// Raw signed 16-bit little-endian PCM.
    Pcm,

    /// Four-bit IMA ADPCM nibble stream.
    ImaAdpcm,
}

/// ILSF storage format code combining memory residency and codec selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IlsfFormat {
    /// Raw PCM streamed from its source container.
    PcmStreamed,

    /// Raw PCM resident in memory.
    PcmResident,

    /// IMA ADPCM streamed from its source container.
    AdpcmStreamed,

    /// IMA ADPCM resident in memory.
    AdpcmResident,
}

impl IlsfFormat {
    /// Maps a header storage format word to its format variant.
    #[must_use]
    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::PcmStreamed),
            1 => Some(Self::PcmResident),
            2 => Some(Self::AdpcmStreamed),
            3 => Some(Self::AdpcmResident),
            _ => None,
        }
    }

    /// Returns the header storage format code.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::PcmStreamed => 0,
            Self::PcmResident => 1,
            Self::AdpcmStreamed => 2,
            Self::AdpcmResident => 3,
        }
    }

    /// Returns the decoded sample codec.
    #[must_use]
    pub const fn codec(self) -> SampleCodec {
        match self {
            Self::PcmStreamed | Self::PcmResident => SampleCodec::Pcm,
            Self::AdpcmStreamed | Self::AdpcmResident => SampleCodec::ImaAdpcm,
        }
    }

    /// Reports whether the format stores its payload resident in memory.
    #[must_use]
    pub const fn is_resident(self) -> bool {
        matches!(self, Self::PcmResident | Self::AdpcmResident)
    }

    /// Reports whether the format streams its payload from the source file.
    #[must_use]
    pub const fn is_streamed(self) -> bool {
        matches!(self, Self::PcmStreamed | Self::AdpcmStreamed)
    }
}
