//! Shared little-endian reads and LOOP header/pixel bounds helpers.

use igix_core::{read_u16_le as core_u16, read_u32_le as core_u32};

use crate::error::{LoopError, LoopErrorKind};
use crate::pixels::TextureFormat;

/// Reads a little-endian `u16` from a validated offset.
pub(crate) fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, LoopError> {
    core_u16(bytes, offset).ok_or_else(|| LoopError::new(LoopErrorKind::InvalidHeader, offset))
}

/// Reads a little-endian `u32` from a validated offset.
pub(crate) fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, LoopError> {
    core_u32(bytes, offset).ok_or_else(|| LoopError::new(LoopErrorKind::InvalidHeader, offset))
}

/// Ensures an input has at least the minimum header size.
pub(crate) fn require_size(bytes: &[u8], minimum_size: usize) -> Result<(), LoopError> {
    if bytes.len() < minimum_size {
        return Err(LoopError::new(LoopErrorKind::TooShort, 0));
    }

    Ok(())
}

/// Returns the LOOP version word after validating the magic bytes.
pub(crate) fn loop_version(bytes: &[u8]) -> Result<u32, LoopError> {
    if &bytes[0..4] != b"LOOP" {
        return Err(LoopError::new(LoopErrorKind::BadMagic, 0));
    }

    read_u32_le(bytes, 4)
}

/// Validates LOOP magic and the expected version after a minimum header size.
pub(crate) fn check_header(
    bytes: &[u8],
    minimum_size: usize,
    expected_version: u32,
) -> Result<(), LoopError> {
    require_size(bytes, minimum_size)?;

    if loop_version(bytes)? != expected_version {
        return Err(LoopError::unsupported_version());
    }

    Ok(())
}

/// Borrowed top-level pixels and remaining bytes of one fixed-header texture.
pub(crate) struct SplitPixels<'a> {
    /// Top-level pixel bytes declared by the texture dimensions and format.
    pub(crate) pixels: &'a [u8],

    /// Bytes following the top-level pixels, possibly carrying mips or trailing data.
    pub(crate) remainder: &'a [u8],
}

impl<'a> SplitPixels<'a> {
    /// Splits a fixed-header texture into top-level pixels and remaining bytes.
    pub(crate) fn split(
        bytes: &'a [u8],
        header_size: usize,
        width: u16,
        height: u16,
        format: TextureFormat,
    ) -> Result<Self, LoopError> {
        let pixel_count = usize::from(width) * usize::from(height);
        let pixel_bytes = pixel_count
            .checked_mul(usize::from(format.bytes_per_texel()))
            .ok_or_else(|| LoopError::invalid_payload_size(header_size))?;
        let pixel_end = header_size
            .checked_add(pixel_bytes)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| LoopError::invalid_payload_size(header_size))?;

        Ok(Self {
            pixels: &bytes[header_size..pixel_end],
            remainder: &bytes[pixel_end..],
        })
    }
}
