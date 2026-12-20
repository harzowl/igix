//! LOOP version 1, 7 and 9 sprite/font surface container parsing.
//!
//! Sprite containers expose each stored surface as a frame with its decoded
//! pixel view, placement metrics, glyph flags and full-page normalized UV
//! rectangle. Pixel data stays borrowed from the input bytes.

use crate::bytes::{check_header, loop_version, read_u16_le, read_u32_le, require_size};
use crate::error::{LoopError, LoopErrorKind};
use crate::pixels::{TextureData, TextureFormat};

/// Size of the LOOP version 1 sprite header before pixels.
const V1_HEADER_SIZE: usize = 0x1c;

/// Size of the LOOP version 7 and version 9 shared header prefix.
const MODERN_HEADER_SIZE: usize = 0x34;

/// Size of one LOOP version 7 surface record.
const V7_RECORD_SIZE: usize = 0x28;

/// Size of one LOOP version 9 surface record.
const V9_RECORD_SIZE: usize = 0x20;

/// Normalized texture-coordinate rectangle for one sprite frame page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteUvRect {
    /// Left normalized texture coordinate.
    pub min_u: f32,

    /// Top normalized texture coordinate.
    pub min_v: f32,

    /// Right normalized texture coordinate.
    pub max_u: f32,

    /// Bottom normalized texture coordinate.
    pub max_v: f32,
}

impl SpriteUvRect {
    /// Full-page rectangle used by per-surface sprite frames.
    pub const FULL: Self = Self {
        min_u: 0.0,
        min_v: 0.0,
        max_u: 1.0,
        max_v: 1.0,
    };
}

/// One parsed sprite surface/frame inside a LOOP sprite container.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteFrame<'a> {
    /// Borrowed texture data for this frame's standalone surface page.
    data: TextureData<'a>,

    /// Zero-based frame index in container record order.
    index: usize,

    /// Raw row-pitch field from the container record.
    pitch: u32,

    /// Signed horizontal advance from the frame record.
    advance: i16,

    /// Signed horizontal bearing from the frame record.
    bearing_x: i16,

    /// Signed vertical bearing from the frame record.
    bearing_y: i16,

    /// Raw frame flags word.
    flags: u32,

    /// Normalized UV rectangle on this frame's texture page.
    uv_rect: SpriteUvRect,
}

impl<'a> SpriteFrame<'a> {
    /// Returns the zero-based frame index.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the texture-page index used by this frame.
    #[must_use]
    pub fn texture_page(&self) -> usize {
        self.index
    }

    /// Returns the standalone pixel view for this frame.
    #[must_use]
    pub fn data(&self) -> &TextureData<'a> {
        &self.data
    }

    /// Returns the raw row-pitch field from the record.
    #[must_use]
    pub fn pitch(&self) -> u32 {
        self.pitch
    }

    /// Returns the signed horizontal advance.
    #[must_use]
    pub fn advance(&self) -> i16 {
        self.advance
    }

    /// Returns the signed horizontal bearing.
    #[must_use]
    pub fn bearing_x(&self) -> i16 {
        self.bearing_x
    }

    /// Returns the signed vertical bearing.
    #[must_use]
    pub fn bearing_y(&self) -> i16 {
        self.bearing_y
    }

    /// Returns the raw frame flags word.
    #[must_use]
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns the normalized UV rectangle on this frame's page.
    #[must_use]
    pub fn uv_rect(&self) -> SpriteUvRect {
        self.uv_rect
    }
}

/// Parsed LOOP sprite container with ordered frame pages.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteContainer<'a> {
    /// LOOP format version: 1, 7 or 9.
    version: u32,

    /// Raw backend options word from the header.
    options: u16,

    /// Optional palette-record byte offset, always zero after validation.
    palette_offset: u32,

    /// Optional character-layout offset for modern sprite/font sheets.
    layout_offset: u32,

    /// Default cell width from modern headers.
    default_cell_width: u32,

    /// Default line height from modern headers.
    default_cell_height: u32,

    /// Parsed surface frames in record order.
    frames: Vec<SpriteFrame<'a>>,
}

impl<'a> SpriteContainer<'a> {
    /// Parses a LOOP version 1, 7 or 9 sprite/font container.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, LoopError> {
        require_size(bytes, 8)?;

        let version = loop_version(bytes)?;

        match version {
            1 => parse_v1(bytes),
            7 => parse_modern(bytes, true),
            9 => parse_modern(bytes, false),
            _ => Err(LoopError::new(LoopErrorKind::UnsupportedVersion, 4)),
        }
    }

    /// Returns the parsed LOOP version.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Returns the raw backend options word from header offset `0x12`.
    #[must_use]
    pub fn options(&self) -> u16 {
        self.options
    }

    /// Returns the validated palette-record offset, always zero when decoded.
    #[must_use]
    pub fn palette_offset(&self) -> u32 {
        self.palette_offset
    }

    /// Returns the optional character-layout offset from header offset `0x1c`.
    #[must_use]
    pub fn layout_offset(&self) -> u32 {
        self.layout_offset
    }

    /// Returns the modern default cell width field.
    #[must_use]
    pub fn default_cell_width(&self) -> u32 {
        self.default_cell_width
    }

    /// Returns the modern default line height field.
    #[must_use]
    pub fn default_cell_height(&self) -> u32 {
        self.default_cell_height
    }

    /// Returns all frames in record order.
    #[must_use]
    pub fn frames(&self) -> &[SpriteFrame<'a>] {
        &self.frames
    }

    /// Returns one frame by record index when present.
    #[must_use]
    pub fn frame(&self, index: usize) -> Option<&SpriteFrame<'a>> {
        self.frames.get(index)
    }
}

/// Validated input for one sprite frame construction.
struct FrameSpec {
    /// Zero-based frame index.
    index: usize,

    /// Input offset of the frame pixel bytes.
    data_offset: usize,

    /// Frame surface width in texels.
    width: u16,

    /// Frame surface height in texels.
    height: u16,

    /// Decoded pixel format.
    format: TextureFormat,

    /// Raw row-pitch field from the frame record.
    pitch: u32,

    /// Signed horizontal advance.
    advance: i16,

    /// Signed horizontal bearing.
    bearing_x: i16,

    /// Signed vertical bearing.
    bearing_y: i16,

    /// Raw backend flags word preserved from the frame record.
    flags: u32,

    /// Record offset used for diagnostics.
    record_offset: usize,
}

/// Parses a LOOP version 1 single-surface sprite container.
fn parse_v1(bytes: &[u8]) -> Result<SpriteContainer<'_>, LoopError> {
    check_header(bytes, V1_HEADER_SIZE, 1)?;
    ensure_no_palette(bytes, 0x0c)?;

    let pitch = u32::from(read_u16_le(bytes, 0x16)?);
    let width = read_u16_le(bytes, 0x18)?;
    let height = read_u16_le(bytes, 0x1a)?;
    let format = sprite_format(2, 0x16)?;
    let spec = FrameSpec {
        index: 0,
        data_offset: V1_HEADER_SIZE,
        width,
        height,
        format,
        pitch,
        advance: 0,
        bearing_x: 0,
        bearing_y: 0,
        flags: 0,
        record_offset: 0x16,
    };
    let frame = build_frame(bytes, spec)?;

    Ok(SpriteContainer {
        version: 1,
        options: 0,
        palette_offset: 0,
        layout_offset: 0,
        default_cell_width: u32::from(width),
        default_cell_height: u32::from(height),
        frames: vec![frame],
    })
}

/// Parses a LOOP version 7 or version 9 multi-surface sprite container.
fn parse_modern(bytes: &[u8], is_v7: bool) -> Result<SpriteContainer<'_>, LoopError> {
    let version = if is_v7 { 7 } else { 9 };

    check_header(bytes, MODERN_HEADER_SIZE, version)?;
    ensure_no_palette(bytes, 0x18)?;

    let options = read_u16_le(bytes, 0x12)?;
    let layout_offset = read_u32_le(bytes, 0x1c)?;
    let count = read_u32_le(bytes, 0x20)? as usize;
    let default_cell_width = read_u32_le(bytes, 0x28)?;
    let default_cell_height = read_u32_le(bytes, 0x2c)?;

    validate_layout(bytes, layout_offset)?;

    let record_size = if is_v7 {
        V7_RECORD_SIZE
    } else {
        V9_RECORD_SIZE
    };
    let table_end = count
        .checked_mul(record_size)
        .and_then(|bytes| MODERN_HEADER_SIZE.checked_add(bytes))
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidSpriteTable, 0x20))?;

    if count == 0 || table_end > bytes.len() {
        return Err(LoopError::new(LoopErrorKind::InvalidSpriteTable, 0x20));
    }

    let header_format = if is_v7 {
        Some(sprite_format(read_u32_le(bytes, 0x30)?, 0x30)?)
    } else {
        None
    };
    let mut frames = Vec::with_capacity(count);

    for index in 0..count {
        let offset = MODERN_HEADER_SIZE + index * record_size;
        let spec = if is_v7 {
            parse_v7_spec(bytes, offset, index, header_format)?
        } else {
            parse_v9_spec(bytes, offset, index)?
        };

        frames.push(build_frame(bytes, spec)?);
    }

    Ok(SpriteContainer {
        version,
        options,
        palette_offset: 0,
        layout_offset,
        default_cell_width,
        default_cell_height,
        frames,
    })
}

/// Extracts one version 7 surface record into a frame specification.
fn parse_v7_spec(
    bytes: &[u8],
    offset: usize,
    index: usize,
    format: Option<TextureFormat>,
) -> Result<FrameSpec, LoopError> {
    let format = format.ok_or_else(|| LoopError::new(LoopErrorKind::UnsupportedFormat, offset))?;
    let width = read_u32_le(bytes, offset + 8)?;
    let height = read_u32_le(bytes, offset + 0x0c)?;
    let width = u16::try_from(width)
        .map_err(|_| LoopError::new(LoopErrorKind::InvalidDimensions, offset + 8))?;
    let height = u16::try_from(height)
        .map_err(|_| LoopError::new(LoopErrorKind::InvalidDimensions, offset + 0x0c))?;

    Ok(FrameSpec {
        index,
        data_offset: read_u32_le(bytes, offset)? as usize,
        width,
        height,
        format,
        pitch: read_u32_le(bytes, offset + 4)?,
        advance: read_u32_le(bytes, offset + 0x10)? as i16,
        bearing_x: read_u32_le(bytes, offset + 0x20)? as i16,
        bearing_y: read_u32_le(bytes, offset + 0x24)? as i16,
        flags: 0,
        record_offset: offset,
    })
}

/// Extracts one version 9 surface record into a frame specification.
fn parse_v9_spec(bytes: &[u8], offset: usize, index: usize) -> Result<FrameSpec, LoopError> {
    let format = sprite_format(read_u32_le(bytes, offset + 4)?, offset + 4)?;

    Ok(FrameSpec {
        index,
        data_offset: read_u32_le(bytes, offset)? as usize,
        width: read_u16_le(bytes, offset + 0x0a)?,
        height: read_u16_le(bytes, offset + 0x0c)?,
        format,
        pitch: u32::from(read_u16_le(bytes, offset + 8)?),
        advance: read_u16_le(bytes, offset + 0x0e)? as i16,
        bearing_x: read_u16_le(bytes, offset + 0x16)? as i16,
        bearing_y: read_u16_le(bytes, offset + 0x18)? as i16,
        flags: read_u32_le(bytes, offset + 0x1c)?,
        record_offset: offset,
    })
}

/// Builds and validates one borrowed sprite frame from its specification.
fn build_frame<'a>(bytes: &'a [u8], spec: FrameSpec) -> Result<SpriteFrame<'a>, LoopError> {
    if spec.width == 0 || spec.height == 0 {
        return Err(LoopError::new(
            LoopErrorKind::InvalidDimensions,
            spec.record_offset,
        ));
    }

    let row_bytes = usize::from(spec.width) * usize::from(spec.format.bytes_per_texel());

    if (spec.pitch as usize) < row_bytes {
        return Err(LoopError::new(
            LoopErrorKind::InvalidPayloadSize,
            spec.record_offset,
        ));
    }

    let byte_len = row_bytes
        .checked_mul(usize::from(spec.height))
        .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidPayloadSize, spec.record_offset))?;
    let end = spec
        .data_offset
        .checked_add(byte_len)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| LoopError::new(LoopErrorKind::InvalidPayloadSize, spec.record_offset))?;

    Ok(SpriteFrame {
        data: TextureData::new(
            bytes,
            spec.width,
            spec.height,
            spec.format,
            &bytes[spec.data_offset..end],
            &[],
            &[],
        ),
        index: spec.index,
        pitch: spec.pitch,
        advance: spec.advance,
        bearing_x: spec.bearing_x,
        bearing_y: spec.bearing_y,
        flags: spec.flags,
        uv_rect: SpriteUvRect::FULL,
    })
}

/// Rejects palette-record offsets outside the decoded unpaletted path.
fn ensure_no_palette(bytes: &[u8], offset: usize) -> Result<(), LoopError> {
    if read_u32_le(bytes, offset)? != 0 {
        return Err(LoopError::new(LoopErrorKind::UnsupportedPalette, offset));
    }

    Ok(())
}

/// Validates an optional character-layout offset when non-zero.
fn validate_layout(bytes: &[u8], layout_offset: u32) -> Result<(), LoopError> {
    let offset = layout_offset as usize;

    if offset != 0 && offset > bytes.len() {
        return Err(LoopError::new(LoopErrorKind::InvalidSpriteTable, 0x1c));
    }

    Ok(())
}

/// Maps a sprite pixel-format code, rejecting mip-chain-only formats.
fn sprite_format(code: u32, offset: usize) -> Result<TextureFormat, LoopError> {
    TextureFormat::from_code(code)
        .filter(|format| !format.has_mip_chain())
        .ok_or_else(|| LoopError::new(LoopErrorKind::UnsupportedFormat, offset))
}
