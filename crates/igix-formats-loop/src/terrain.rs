//! LOOP version 9 terrain texture atlas parsing.

use crate::bytes::{check_header, read_u16_le, read_u32_le};
use crate::error::{LoopError, LoopErrorKind};
use crate::pixels::{TextureData, TextureFormat};

/// Size of the LOOP version 9 atlas header in bytes.
const HEADER_SIZE: usize = 0x34;

/// Size of one terrain block record in bytes.
const BLOCK_RECORD_SIZE: usize = 0x20;

/// One RGB texture block inside a terrain atlas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainBlock<'a> {
    /// Shared borrowed pixel view for this block.
    data: TextureData<'a>,

    /// Zero-based block index in atlas order.
    index: usize,

    /// Input byte offset of the block pixel data.
    pixel_offset: usize,

    /// Raw row pitch field from the block record.
    pitch: u16,
}

impl<'a> TerrainBlock<'a> {
    /// Returns the zero-based block index in atlas order.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the input byte offset of the block pixels.
    #[must_use]
    pub fn pixel_offset(&self) -> usize {
        self.pixel_offset
    }

    /// Returns the raw pitch field from the block record.
    #[must_use]
    pub fn pitch(&self) -> u16 {
        self.pitch
    }

    /// Returns the shared borrowed pixel view for this block.
    #[must_use]
    pub fn data(&self) -> &TextureData<'a> {
        &self.data
    }
}

/// Parsed LOOP version 9 terrain texture atlas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainAtlas<'a> {
    /// Complete original input bytes.
    bytes: &'a [u8],

    /// Texture blocks in record order.
    blocks: Vec<TerrainBlock<'a>>,

    /// Embedded LOOP version 6 trailer bytes, possibly empty.
    trailer: &'a [u8],
}

impl<'a> TerrainAtlas<'a> {
    /// Parses a LOOP version 9 terrain atlas.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, LoopError> {
        check_header(bytes, HEADER_SIZE, 9)?;

        let trailer_offset = read_u32_le(bytes, 0x1c)? as usize;
        let block_count = read_u32_le(bytes, 0x20)? as usize;
        let records_end = block_count
            .checked_mul(BLOCK_RECORD_SIZE)
            .and_then(|records| HEADER_SIZE.checked_add(records))
            .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidBlockTable, 0x20))?;

        if trailer_offset < records_end || trailer_offset > bytes.len() {
            return Err(LoopError::new(LoopErrorKind::InvalidBlockTable, 0x1c));
        }

        validate_trailer(bytes, trailer_offset)?;

        let mut blocks = Vec::with_capacity(block_count);

        for index in 0..block_count {
            blocks.push(parse_block(bytes, index, trailer_offset)?);
        }

        Ok(Self {
            bytes,
            blocks,
            trailer: &bytes[trailer_offset..],
        })
    }

    /// Returns the complete original input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the atlas blocks in record order.
    #[must_use]
    pub fn blocks(&self) -> &[TerrainBlock<'a>] {
        &self.blocks
    }

    /// Returns the embedded trailer bytes, or an empty slice when absent.
    #[must_use]
    pub fn trailer(&self) -> &'a [u8] {
        self.trailer
    }
}

/// Validates the optional embedded LOOP version 6 trailer header.
fn validate_trailer(bytes: &[u8], trailer_offset: usize) -> Result<(), LoopError> {
    if trailer_offset == bytes.len() {
        return Ok(());
    }

    if bytes.len() - trailer_offset < 8 {
        return Err(LoopError::new(
            LoopErrorKind::InvalidTrailer,
            trailer_offset,
        ));
    }

    if &bytes[trailer_offset..trailer_offset + 4] != b"LOOP"
        || read_u32_le(bytes, trailer_offset + 4)? != 6
    {
        return Err(LoopError::new(
            LoopErrorKind::InvalidTrailer,
            trailer_offset,
        ));
    }

    Ok(())
}

/// Parses one terrain block record and its borrowed pixel region.
fn parse_block<'a>(
    bytes: &'a [u8],
    index: usize,
    trailer_offset: usize,
) -> Result<TerrainBlock<'a>, LoopError> {
    let record = HEADER_SIZE + index * BLOCK_RECORD_SIZE;
    let pixel_offset = read_u32_le(bytes, record)? as usize;
    let format = TextureFormat::from_code(read_u32_le(bytes, record + 4)?)
        .filter(|format| !format.has_mip_chain())
        .ok_or_else(|| LoopError::new(LoopErrorKind::UnsupportedFormat, record + 4))?;
    let pitch = read_u16_le(bytes, record + 8)?;
    let width = read_u16_le(bytes, record + 10)?;
    let height = read_u16_le(bytes, record + 12)?;

    if width == 0 || height == 0 {
        return Err(LoopError::new(LoopErrorKind::InvalidBlockData, record + 10));
    }

    let expected_pitch = usize::from(width) * usize::from(format.bytes_per_texel());

    if usize::from(pitch) < expected_pitch {
        return Err(LoopError::new(LoopErrorKind::InvalidBlockData, record + 8));
    }

    let block_bytes = expected_pitch
        .checked_mul(usize::from(height))
        .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidBlockData, record))?;
    let pixel_end = pixel_offset
        .checked_add(block_bytes)
        .filter(|end| *end <= trailer_offset)
        .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidBlockData, record))?;

    Ok(TerrainBlock {
        data: TextureData::new(
            bytes,
            width,
            height,
            format,
            &bytes[pixel_offset..pixel_end],
            &[],
            &[],
        ),
        index,
        pixel_offset,
        pitch,
    })
}
