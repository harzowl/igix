//! LOOP version 11 texture parsing and mip-chain sizing.

use crate::bytes::{SplitPixels, check_header, read_u16_le, read_u32_le};
use crate::error::{LoopError, LoopErrorKind};
use crate::pixels::{TextureData, TextureFormat};

/// Size of the LOOP version 11 header in bytes.
const HEADER_SIZE: usize = 32;

/// Parsed LOOP version 11 texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureModern<'a> {
    /// Shared borrowed pixel view and payload slices.
    data: TextureData<'a>,

    /// Raw flags/options field from header offset 20.
    flags: u16,

    /// Declared bytes per top-level texel.
    bytes_per_texel: u16,
}

impl<'a> TextureModern<'a> {
    /// Parses a LOOP version 11 texture.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, LoopError> {
        check_header(bytes, HEADER_SIZE, 11)?;

        let format = TextureFormat::from_code(read_u32_le(bytes, 8)?)
            .ok_or_else(|| LoopError::unsupported_format(8))?;
        let flags = read_u16_le(bytes, 20)?;
        let width = read_u16_le(bytes, 22)?;
        let height = read_u16_le(bytes, 24)?;

        if width == 0
            || height == 0
            || width != read_u16_le(bytes, 26)?
            || height != read_u16_le(bytes, 28)?
        {
            return Err(LoopError::invalid_dimensions(22));
        }

        let bytes_per_texel = read_u16_le(bytes, 30)?;

        if bytes_per_texel != format.bytes_per_texel() {
            return Err(LoopError::invalid_payload_size(30));
        }

        let split = SplitPixels::split(bytes, HEADER_SIZE, width, height, format)?;
        let (mip_chain, trailing) = if format.has_mip_chain() {
            let required = mip_chain_bytes(width, height)
                .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidMipChain, HEADER_SIZE))?;

            if split.remainder.len() < required {
                return Err(LoopError::new(LoopErrorKind::InvalidMipChain, HEADER_SIZE));
            }

            split.remainder.split_at(required)
        } else {
            (&[][..], split.remainder)
        };

        Ok(Self {
            data: TextureData::new(
                bytes,
                width,
                height,
                format,
                split.pixels,
                mip_chain,
                trailing,
            ),
            flags,
            bytes_per_texel,
        })
    }

    /// Returns the raw flags/options field.
    #[must_use]
    pub fn flags(&self) -> u16 {
        self.flags
    }

    /// Returns the declared bytes per top-level texel.
    #[must_use]
    pub fn bytes_per_texel(&self) -> u16 {
        self.bytes_per_texel
    }
}

/// Computes the format-67 mip-chain byte length.
///
/// Levels halve both dimensions with a floor of one while both current
/// dimensions exceed one, stopping as soon as either dimension reaches one.
fn mip_chain_bytes(width: u16, height: u16) -> Option<usize> {
    let mut current_width = usize::from(width);
    let mut current_height = usize::from(height);
    let mut total = 0_usize;

    while current_width > 1 && current_height > 1 {
        current_width = (current_width >> 1).max(1);
        current_height = (current_height >> 1).max(1);

        let level_pixels = current_width.checked_mul(current_height)?;

        total = total.checked_add(level_pixels.checked_mul(4)?)?;
    }

    Some(total)
}

impl<'a> crate::pixels::TextureDataView<'a> for TextureModern<'a> {
    fn texture_data(&self) -> &TextureData<'a> {
        &self.data
    }
}
