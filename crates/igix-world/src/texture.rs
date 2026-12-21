//! Decoded scene textures, texture coordinates and lightmap ramps.

use igix_formats_loop::{LoopTexture, TextureData, TextureFormat};
use igix_formats_terrain::LightmapChunk;

pub use igix_formats_loop::Rgba8;

use crate::error::{WorldError, WorldErrorKind};
use crate::material::{MaterialDrawState, TextureSampler};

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneTexture {
    /// Logical resource or terrain texture identifier.
    pub name: String,

    /// Texture width in texels.
    pub width: u32,

    /// Texture height in texels.
    pub height: u32,

    /// Display-space RGBA pixels in row-major order.
    pub pixels: Vec<Rgba8>,

    /// Sampler state applied by the baseline material for this texture.
    pub sampler: TextureSampler,

    /// Whether the source encoding carried an explicit alpha channel.
    pub has_alpha: bool,
}

impl SceneTexture {
    /// Creates a texture without an explicit source alpha channel.
    #[must_use]
    pub fn without_alpha(
        name: String,
        width: u32,
        height: u32,
        pixels: Vec<Rgba8>,
        sampler: TextureSampler,
    ) -> Self {
        Self {
            name,
            width,
            height,
            pixels,
            sampler,
            has_alpha: false,
        }
    }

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
}

/// Decodes one LOOP v11 model or sky texture into display-space RGBA pixels.
pub(crate) fn decode_loop_texture(
    bytes: &[u8],
    name: &str,
    logical_input: &str,
    sampler: TextureSampler,
) -> Result<SceneTexture, WorldError> {
    let parsed =
        LoopTexture::parse(bytes).map_err(|error| WorldError::from_loop(logical_input, &error))?;

    let LoopTexture::Texture { texture } = parsed else {
        return Err(WorldError::format(
            logical_input,
            Some(0),
            "texture is not LOOP version 11",
        ));
    };

    scene_texture_from_data(texture.data(), name, logical_input, sampler)
}

/// Decodes one borrowed LOOP pixel view into a validated display-space texture.
pub(crate) fn scene_texture_from_data(
    data: &TextureData<'_>,
    name: &str,
    logical_input: &str,
    sampler: TextureSampler,
) -> Result<SceneTexture, WorldError> {
    let pixels = data.decode_pixels();
    let expected = usize::from(data.width()) * usize::from(data.height());

    if pixels.len() != expected {
        return Err(WorldError::format(
            logical_input,
            None,
            "decoded pixel count disagrees with texture dimensions",
        ));
    }

    Ok(SceneTexture {
        name: name.to_owned(),
        width: u32::from(data.width()),
        height: u32::from(data.height()),
        pixels,
        sampler,
        has_alpha: has_explicit_alpha(data.format()),
    })
}

/// Decodes every block of a LOOP v9 terrain atlas into clamped RGB textures.
pub(crate) fn decode_terrain_atlas(
    bytes: &[u8],
    logical_input: &str,
) -> Result<Vec<SceneTexture>, WorldError> {
    let parsed =
        LoopTexture::parse(bytes).map_err(|error| WorldError::from_loop(logical_input, &error))?;

    let LoopTexture::Terrain { atlas } = parsed else {
        return Err(WorldError::format(
            logical_input,
            Some(0),
            "terrain texture collection is not LOOP version 9",
        ));
    };
    let sampler = MaterialDrawState::terrain_base().sampler;
    let mut textures = Vec::with_capacity(atlas.blocks().len());

    for block in atlas.blocks() {
        let data = block.data();
        let pixels = data.decode_pixels();

        textures.push(SceneTexture::without_alpha(
            format!("terrain/texture_{}", block.index()),
            u32::from(data.width()),
            u32::from(data.height()),
            pixels,
            sampler,
        ));
    }

    Ok(textures)
}

/// Builds one indexed lightmap texture by mapping texel bytes through a ramp.
pub(crate) fn build_lightmap_texture(
    index: usize,
    chunk: &LightmapChunk<'_>,
    palette: &[Rgba8],
    sampler: TextureSampler,
) -> Result<SceneTexture, WorldError> {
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

    Ok(SceneTexture::without_alpha(
        format!("terrain/lightmap_{index}"),
        chunk.dimension(),
        chunk.dimension(),
        pixels,
        sampler,
    ))
}

/// Reports whether the LOOP format stores a meaningful alpha channel.
fn has_explicit_alpha(format: TextureFormat) -> bool {
    matches!(
        format,
        TextureFormat::Argb8888 | TextureFormat::Argb8888WithMips
    )
}
