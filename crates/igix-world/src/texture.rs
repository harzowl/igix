//! Decoded scene textures, texture coordinates and lightmap ramps.

use igix_formats_loop::{LoopTexture, TextureData, TextureDataView, TextureFormat};
use igix_formats_terrain::LightmapChunk;

pub use igix_formats_loop::Rgba8;

use crate::error::{WorldError, WorldErrorKind};
use crate::material::TextureSampler;

/// One texture coordinate pair stored on scene and model vertices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureCoordinate {
    /// Horizontal texture coordinate.
    pub u: f32,

    /// Vertical texture coordinate.
    pub v: f32,
}

impl TextureCoordinate {
    /// Returns the origin coordinate used when a layer is absent.
    #[must_use]
    pub fn zero() -> Self {
        Self { u: 0.0, v: 0.0 }
    }
}

/// Decoded display-space RGBA texture with its baseline sampler state.
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[builder(start_fn = new)]
pub struct SceneTexture {
    /// Logical resource or terrain texture identifier.
    #[builder(start_fn, into)]
    pub name: String,

    /// Texture width in texels.
    #[builder(start_fn)]
    pub width: u32,

    /// Texture height in texels.
    #[builder(start_fn)]
    pub height: u32,

    /// Display-space RGBA pixels in row-major order.
    #[builder(start_fn)]
    pub pixels: Vec<Rgba8>,

    /// Sampler state applied by the baseline material for this texture.
    #[builder(start_fn)]
    pub sampler: TextureSampler,

    /// Whether the source encoding carried explicit alpha information. Defaults to `false`.
    #[builder(default)]
    pub has_alpha: bool,
}

impl SceneTexture {
    /// Reads one pixel by row-major coordinates, or `None` outside bounds.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Rgba8> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let index = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?;

        self.pixels.get(index).copied()
    }

    /// Reports whether this texture contains transparent or translucent texels.
    ///
    /// Any texture with alpha below full opacity uses soft alpha blending instead of
    /// the opaque cutout mask, covering tree canopies, fences, wires and other
    /// cutout or graded-alpha sprite sections alike.
    pub(crate) fn uses_alpha_blending(&self) -> bool {
        self.pixels.iter().any(|pixel| pixel.alpha < 255)
    }

    /// Decodes one LOOP v11 model or sky texture into display-space RGBA pixels.
    pub(crate) fn from_loop(
        bytes: &[u8],
        name: &str,
        logical_input: &str,
        sampler: TextureSampler,
    ) -> Result<Self, WorldError> {
        let parsed = LoopTexture::parse(bytes)
            .map_err(|error| WorldError::from_loop(logical_input, &error))?;

        let LoopTexture::Texture { texture } = parsed else {
            return Err(WorldError::format(
                logical_input,
                Some(0),
                "texture is not LOOP version 11",
            ));
        };

        Self::from_data(texture.data(), name, logical_input, sampler)
    }

    /// Decodes one borrowed LOOP pixel view into a validated display-space texture.
    pub(crate) fn from_data(
        data: &TextureData<'_>,
        name: &str,
        logical_input: &str,
        sampler: TextureSampler,
    ) -> Result<Self, WorldError> {
        let pixels = data.decode_pixels();
        let expected = usize::from(data.width()) * usize::from(data.height());

        if pixels.len() != expected {
            return Err(WorldError::format(
                logical_input,
                None,
                "decoded pixel count disagrees with texture dimensions",
            ));
        }

        Ok(Self::new(
            name.to_owned(),
            u32::from(data.width()),
            u32::from(data.height()),
            pixels,
            sampler,
        )
        .has_alpha(has_explicit_alpha(data.format()))
        .build())
    }

    /// Builds one indexed lightmap texture by mapping texel bytes through a ramp.
    pub(crate) fn from_lightmap(
        index: usize,
        chunk: &LightmapChunk<'_>,
        palette: &[Rgba8],
        sampler: TextureSampler,
    ) -> Result<Self, WorldError> {
        if palette.len() != 256 {
            return Err(WorldError::context(
                WorldErrorKind::InvalidScene,
                "terrain/lightmap",
                format!("palette has {} entries instead of 256", palette.len()),
            ));
        }

        let mut pixels = Vec::with_capacity(chunk.texels().len());

        for texel in chunk.texels() {
            let mapped = palette.get(usize::from(*texel)).copied().ok_or_else(|| {
                WorldError::context(
                    WorldErrorKind::InvalidScene,
                    "terrain/lightmap",
                    "palette index outside 0..=255",
                )
            })?;

            pixels.push(mapped);
        }

        Ok(Self::new(
            format!("terrain/lightmap_{index}"),
            chunk.dimension(),
            chunk.dimension(),
            pixels,
            sampler,
        )
        .build())
    }
}

/// Reports whether the LOOP format stores meaningful alpha information.
fn has_explicit_alpha(format: TextureFormat) -> bool {
    matches!(
        format,
        TextureFormat::Rgb555 | TextureFormat::ArgbOpaque | TextureFormat::Argb8888WithMips
    )
}
