#![deny(unsafe_code)]

//! LOOP texture, terrain-atlas and sprite container decoding.
//!
//! The crate parses standalone and archive-borrowed LOOP bytes for texture
//! versions 2, 9 and 11 plus sprite/font containers for versions 1, 7 and 9,
//! decodes the supported pixel formats into RGBA bytes, and keeps mip-chain
//! and trailing payload bytes available without copying the input.

mod bytes;
mod error;
mod legacy;
mod pixels;
mod sprite;
mod terrain;
mod texture;

pub use error::{LoopError, LoopErrorKind};
pub use legacy::LegacyTexture;
pub use pixels::{Rgba8, TextureData, TextureDataView, TextureFormat};
pub use sprite::{SpriteContainer, SpriteFrame, SpriteUvRect};
pub use terrain::{TerrainAtlas, TerrainBlock};
pub use texture::TextureModern;

/// Parsed LOOP file of any supported version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopTexture<'a> {
    /// Version 2 standalone RGB555 texture used by flares and shadows.
    Legacy {
        /// Parsed legacy pixel container.
        texture: LegacyTexture<'a>,
    },

    /// Version 9 terrain texture atlas with RGB555 blocks and trailer.
    Terrain {
        /// Parsed terrain block table and pixels.
        atlas: TerrainAtlas<'a>,
    },

    /// Version 11 model, sky or effect pixel container.
    Texture {
        /// Parsed top-level pixels, mip chain and trailing bytes.
        texture: TextureModern<'a>,
    },
}

impl<'a> LoopTexture<'a> {
    /// Parses a LOOP file by dispatching on its header version.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, LoopError> {
        bytes::require_size(bytes, 8)?;

        let version = bytes::loop_version(bytes)?;

        match version {
            2 => LegacyTexture::parse(bytes).map(|texture| Self::Legacy { texture }),
            9 => TerrainAtlas::parse(bytes).map(|atlas| Self::Terrain { atlas }),
            11 => TextureModern::parse(bytes).map(|texture| Self::Texture { texture }),
            _ => Err(LoopError::unsupported_version()),
        }
    }

    /// Returns the LOOP version number of this parsed file.
    #[must_use]
    pub fn version(&self) -> u32 {
        match self {
            Self::Legacy { .. } => 2,
            Self::Terrain { .. } => 9,
            Self::Texture { .. } => 11,
        }
    }
}

#[cfg(test)]
mod tests;
