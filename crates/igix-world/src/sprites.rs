//! Shared compressed-sprite archive decoding helpers.

use igix_formats_ilff::ResourceArchive;
use igix_formats_loop::SpriteContainer;

use crate::material::TextureSampler;
use crate::texture::{Rgba8, SceneTexture};

/// Reads the body payload for one archive entry selected by filename suffix.
pub(crate) fn archive_entry_body<'a>(
    archive: &'a ResourceArchive<'a>,
    file_name: &str,
) -> Option<&'a [u8]> {
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.name().ends_with(file_name))?;

    entry.value().as_body()
}

impl SceneTexture {
    /// Decodes the first frame of one sprite archive entry into display pixels.
    pub(crate) fn from_sprite(archive: &ResourceArchive<'_>, file_name: &str) -> Option<Self> {
        let body = archive_entry_body(archive, file_name)?;
        let container = SpriteContainer::parse(body).ok()?;
        let frame = container.frame(0)?;
        let data = frame.data();
        let width = u32::from(data.width());
        let height = u32::from(data.height());
        let pixels: Vec<Rgba8> = data.decode_pixels();

        if pixels.len() != (width as usize).checked_mul(height as usize)? {
            return None;
        }

        Some(
            Self::new(
                file_name.to_owned(),
                width,
                height,
                pixels,
                TextureSampler::sprite(),
            )
            .has_alpha(true)
            .build(),
        )
    }
}
