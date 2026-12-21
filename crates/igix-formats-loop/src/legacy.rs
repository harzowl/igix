//! LOOP version 2 standalone texture parsing.

use crate::bytes::{SplitPixels, check_header, read_u16_le};
use crate::error::LoopError;
use crate::pixels::{TextureData, TextureFormat};

/// Size of the LOOP version 2 header in bytes.
const HEADER_SIZE: usize = 24;

/// Parsed LOOP version 2 standalone RGB555 texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTexture<'a> {
    /// Shared borrowed pixel view and payload slices.
    data: TextureData<'a>,

    /// Row pitch field from header offset 16.
    pitch: u16,
}

impl<'a> LegacyTexture<'a> {
    /// Parses a LOOP version 2 texture.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, LoopError> {
        check_header(bytes, HEADER_SIZE, 2)?;

        let pitch = read_u16_le(bytes, 16)?;
        let height = read_u16_le(bytes, 18)?;
        let width = read_u16_le(bytes, 20)?;
        let format = TextureFormat::from_code(u32::from(read_u16_le(bytes, 22)?))
            .filter(|format| *format == TextureFormat::Rgb555)
            .ok_or_else(|| LoopError::unsupported_format(22))?;

        if width == 0 || height == 0 {
            return Err(LoopError::invalid_dimensions(20));
        }

        let split = SplitPixels::split(bytes, HEADER_SIZE, width, height, format)?;

        Ok(Self {
            data: TextureData::without_mips(
                bytes,
                width,
                height,
                format,
                split.pixels,
                split.remainder,
            ),
            pitch,
        })
    }

    /// Returns the raw header pitch field.
    #[must_use]
    pub fn pitch(&self) -> u16 {
        self.pitch
    }
}

impl<'a> crate::pixels::TextureDataView<'a> for LegacyTexture<'a> {
    fn texture_data(&self) -> &TextureData<'a> {
        &self.data
    }
}
