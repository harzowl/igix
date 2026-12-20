//! ILSF sample header parsing, metadata and PCM decoding.

use igix_core::read_u16_le as core_u16;
use igix_core::read_u32_le as core_u32;

use crate::adpcm::AdpcmDecodeState;
use crate::error::{IlsfError, IlsfErrorKind};
use crate::format::{IlsfFormat, SampleCodec};

/// Size of the ILSF header before the audio payload.
const HEADER_SIZE: usize = 0x14;

/// Parsed ILSF audio sample borrowing its payload bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IlsfSample<'a> {
    /// Decoded storage format and residency mode.
    format: IlsfFormat,

    /// Declared decoded sample width in bits.
    bits_per_sample: u16,

    /// Interleaved channel count.
    channels: u16,

    /// Header reserved word preserved without interpretation.
    reserved: u16,

    /// Sample rate in hertz.
    sample_rate: u32,

    /// Sample frame count per channel.
    frame_count: u32,

    /// Packed PCM or ADPCM payload bytes from header end to declared data end.
    payload: &'a [u8],

    /// Raw input bytes trailing after the declared payload.
    trailing: &'a [u8],
}

impl<'a> IlsfSample<'a> {
    /// Parses and validates one ILSF sample container.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, IlsfError> {
        require_header(bytes)?;
        validate_magic(bytes)?;

        let format = parse_format(bytes)?;
        let bits_per_sample = read_u16(bytes, 0x06)?;
        let channels = read_u16(bytes, 0x08)?;
        let reserved = read_u16(bytes, 0x0a)?;
        let sample_rate = read_u32(bytes, 0x0c)?;
        let frame_count = read_u32(bytes, 0x10)?;

        validate_header_fields(bits_per_sample, channels, sample_rate, frame_count)?;

        let required = payload_bytes(format, frame_count, channels)?;
        let payload_end = HEADER_SIZE
            .checked_add(required)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| IlsfError::new(IlsfErrorKind::InvalidPayloadSize, 0x14))?;

        Ok(Self {
            format,
            bits_per_sample,
            channels,
            reserved,
            sample_rate,
            frame_count,
            payload: &bytes[HEADER_SIZE..payload_end],
            trailing: &bytes[payload_end..],
        })
    }

    /// Returns the storage format and residency mode.
    #[must_use]
    pub fn format(&self) -> IlsfFormat {
        self.format
    }

    /// Returns the decoded sample codec.
    #[must_use]
    pub fn codec(&self) -> SampleCodec {
        self.format.codec()
    }

    /// Returns the declared decoded bits per sample.
    #[must_use]
    pub fn bits_per_sample(&self) -> u16 {
        self.bits_per_sample
    }

    /// Returns the interleaved channel count.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Returns the reserved header word without interpretation.
    #[must_use]
    pub fn reserved(&self) -> u16 {
        self.reserved
    }

    /// Returns the sample rate in hertz.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the sample frame count per channel.
    #[must_use]
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// Returns the minimal payload slice required by the declared frames.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }

    /// Returns any bytes after the declared payload region.
    #[must_use]
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }

    /// Decodes the full sample to interleaved signed 16-bit PCM.
    ///
    /// ADPCM samples start from zeroed decoder state, so replaying or looping
    /// a sample through this method matches retail restart reset behavior.
    pub fn decode_pcm(&self) -> Result<Vec<i16>, IlsfError> {
        let mut state = AdpcmDecodeState::new(self.channels)?;

        self.decode_pcm_with_state(&mut state)
    }

    /// Decodes an ADPCM payload while advancing caller-owned state, or decodes
    /// raw PCM independently of the supplied state.
    pub fn decode_pcm_with_state(
        &self,
        state: &mut AdpcmDecodeState,
    ) -> Result<Vec<i16>, IlsfError> {
        match self.format.codec() {
            SampleCodec::Pcm => Ok(decode_raw_pcm(self.payload)),
            SampleCodec::ImaAdpcm => {
                if state.channels() != self.channels as u8 {
                    return Err(IlsfError::new(IlsfErrorKind::InvalidChannels, 0));
                }

                state.decode_frames(self.payload, self.frame_count)
            }
        }
    }
}

/// Ensures the input contains the fixed ILSF header.
fn require_header(bytes: &[u8]) -> Result<(), IlsfError> {
    if bytes.len() < HEADER_SIZE {
        return Err(IlsfError::new(IlsfErrorKind::TooShort, 0));
    }

    Ok(())
}

/// Validates the four-byte ILSF magic prefix.
fn validate_magic(bytes: &[u8]) -> Result<(), IlsfError> {
    if &bytes[0..4] != b"ILSF" {
        return Err(IlsfError::new(IlsfErrorKind::BadMagic, 0));
    }

    Ok(())
}

/// Reads and validates the storage format word at header offset four.
fn parse_format(bytes: &[u8]) -> Result<IlsfFormat, IlsfError> {
    let code = read_u16(bytes, 0x04)?;

    IlsfFormat::from_code(code)
        .ok_or_else(|| IlsfError::new(IlsfErrorKind::UnsupportedFormat, 0x04))
}

/// Validates fixed header fields shared by all storage formats.
fn validate_header_fields(
    bits_per_sample: u16,
    channels: u16,
    sample_rate: u32,
    frame_count: u32,
) -> Result<(), IlsfError> {
    if bits_per_sample != 16 {
        return Err(IlsfError::new(IlsfErrorKind::UnsupportedBits, 0x06));
    }

    if !(1..=2).contains(&channels) {
        return Err(IlsfError::new(IlsfErrorKind::InvalidChannels, 0x08));
    }

    if sample_rate == 0 {
        return Err(IlsfError::new(IlsfErrorKind::InvalidSampleRate, 0x0c));
    }

    if frame_count == 0 {
        return Err(IlsfError::new(IlsfErrorKind::InvalidFrameCount, 0x10));
    }

    Ok(())
}

/// Computes the minimum payload byte count for one format and frame count.
fn payload_bytes(format: IlsfFormat, frame_count: u32, channels: u16) -> Result<usize, IlsfError> {
    let samples = usize::try_from(frame_count)
        .ok()
        .and_then(|frames| usize::from(channels).checked_mul(frames))
        .ok_or_else(|| IlsfError::new(IlsfErrorKind::InvalidPayloadSize, 0x10))?;

    let bytes = match format.codec() {
        SampleCodec::Pcm => samples
            .checked_mul(2)
            .ok_or_else(|| IlsfError::new(IlsfErrorKind::InvalidPayloadSize, 0x10))?,
        SampleCodec::ImaAdpcm => samples
            .checked_add(1)
            .map(|nibbles| nibbles / 2)
            .ok_or_else(|| IlsfError::new(IlsfErrorKind::InvalidPayloadSize, 0x10))?,
    };

    Ok(bytes)
}

/// Reads one little-endian `u16` header field.
fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, IlsfError> {
    core_u16(bytes, offset).ok_or_else(|| IlsfError::new(IlsfErrorKind::TooShort, offset))
}

/// Reads one little-endian `u32` header field.
fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, IlsfError> {
    core_u32(bytes, offset).ok_or_else(|| IlsfError::new(IlsfErrorKind::TooShort, offset))
}

/// Converts little-endian raw PCM payload bytes into signed samples.
fn decode_raw_pcm(payload: &[u8]) -> Vec<i16> {
    payload
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| i16::from_le_bytes(*bytes))
        .collect()
}
