//! Terrain indexed lightmap (`.lmp`) sequence parsing.

use igix_core::read_u32_le;

use crate::error::{TerrainError, TerrainErrorKind};

/// One square indexed lightmap chunk from a `.lmp` sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightmapChunk<'a> {
    /// Absolute byte offset of the chunk dimension word in the `.lmp` file.
    offset: usize,

    /// Square chunk width and height in texels.
    dimension: u32,

    /// Borrowed row-major palette-index bytes of `dimension * dimension` texels.
    texels: &'a [u8],
}

impl<'a> LightmapChunk<'a> {
    /// Returns the byte offset of this chunk's dimension word.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Returns the square chunk dimension in texels.
    #[must_use]
    pub fn dimension(&self) -> u32 {
        self.dimension
    }

    /// Returns the raw square palette-index buffer.
    #[must_use]
    pub fn texels(&self) -> &'a [u8] {
        self.texels
    }

    /// Samples one palette index using row-major coordinates.
    #[must_use]
    pub fn texel(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.dimension || y >= self.dimension {
            return None;
        }

        let stride = self.dimension as usize;
        let index = y as usize * stride + x as usize;

        self.texels.get(index).copied()
    }
}

/// Parsed `.lmp` file holding sequential square indexed lightmap chunks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainLightmaps<'a> {
    /// Complete original `.lmp` input bytes.
    bytes: &'a [u8],

    /// Chunks in file order with no global header.
    chunks: Vec<LightmapChunk<'a>>,

    /// Trailing all-zero bytes preserved after a populated chunk sequence.
    trailing: &'a [u8],
}

impl<'a> TerrainLightmaps<'a> {
    /// Parses sequential dimension-prefixed chunks and validates every square extent.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TerrainError> {
        let mut chunks = Vec::new();
        let mut position = 0_usize;
        let mut trailing = &bytes[bytes.len()..];

        while position < bytes.len() {
            if bytes.len() - position < 4 {
                return Err(TerrainError::new(
                    TerrainErrorKind::InvalidLightmapHeader,
                    position,
                ));
            }

            let dimension = read_u32_le(bytes, position).ok_or_else(|| {
                TerrainError::new(TerrainErrorKind::InvalidLightmapHeader, position)
            })?;

            if dimension == 0 {
                if !chunks.is_empty() && bytes[position..].iter().all(|byte| *byte == 0) {
                    trailing = &bytes[position..];
                    break;
                }

                return Err(TerrainError::new(
                    TerrainErrorKind::InvalidLightmapDimension,
                    position,
                ));
            }

            let side = usize::try_from(dimension).map_err(|_| {
                TerrainError::new(TerrainErrorKind::InvalidLightmapBounds, position)
            })?;
            let texel_count = side.checked_mul(side).ok_or_else(|| {
                TerrainError::new(TerrainErrorKind::InvalidLightmapBounds, position)
            })?;
            let data_start = position + 4;
            let data_end = data_start
                .checked_add(texel_count)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| {
                    TerrainError::new(TerrainErrorKind::InvalidLightmapBounds, position)
                })?;

            chunks.push(LightmapChunk {
                offset: position,
                dimension,
                texels: &bytes[data_start..data_end],
            });
            position = data_end;
        }

        Ok(Self {
            bytes,
            chunks,
            trailing,
        })
    }

    /// Returns the complete original `.lmp` input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns every parsed lightmap chunk in file order.
    #[must_use]
    pub fn chunks(&self) -> &[LightmapChunk<'a>] {
        &self.chunks
    }

    /// Returns one chunk by sequence index.
    #[must_use]
    pub fn chunk(&self, index: usize) -> Option<&LightmapChunk<'a>> {
        self.chunks.get(index)
    }

    /// Returns trailing all-zero padding preserved after populated chunks.
    #[must_use]
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }
}
