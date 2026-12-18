//! Image table construction and global texture-index offsets.

use bevy::image::Image;
use igix_world::{SceneTexture, WorldScene};

use crate::image::{texture_to_image, white_image};

/// Upload-ready image table with index offsets for each scene texture family.
#[derive(Debug)]
pub(crate) struct TextureTable {
    /// Image assets in upload order; zero is the white fallback.
    images: Vec<Image>,

    /// Global image index of the first model texture.
    model_base: usize,

    /// Global image index of the first object lightmap page texture.
    object_lightmap_base: usize,

    /// Global image index of the first terrain atlas texture.
    terrain_base: usize,

    /// Global image index of the first lightmap chunk texture.
    lightmap_base: usize,

    /// Global image index of the first sky cloud texture.
    sky_base: usize,
}

impl TextureTable {
    /// Converts all scene texture families into display-space images.
    pub(crate) fn build(world: &WorldScene) -> Self {
        let total = 1
            + world.model_textures.len()
            + world.object_lightmap_textures.len()
            + world.terrain_textures.len()
            + world.lightmap_textures.len()
            + world.sky.textures.len();
        let mut images = Vec::with_capacity(total);

        images.push(white_image());

        let model_base = images.len();

        append_textures(&mut images, &world.model_textures);

        let object_lightmap_base = images.len();

        append_textures(&mut images, &world.object_lightmap_textures);

        let terrain_base = images.len();

        append_textures(&mut images, &world.terrain_textures);

        let lightmap_base = images.len();

        append_textures(&mut images, &world.lightmap_textures);

        let sky_base = images.len();

        append_textures(&mut images, &world.sky.textures);

        Self {
            images,
            model_base,
            object_lightmap_base,
            terrain_base,
            lightmap_base,
            sky_base,
        }
    }

    /// Returns the global image index for an optional model texture.
    pub(crate) fn model_index(&self, index: Option<usize>) -> usize {
        match index {
            Some(index) => self.model_base + index,
            None => 0,
        }
    }

    /// Returns the global image index for one object lightmap page.
    pub(crate) fn object_lightmap_index(&self, index: usize) -> usize {
        self.object_lightmap_base + index
    }

    /// Returns the global image index for one terrain atlas block.
    pub(crate) fn terrain_index(&self, index: usize) -> usize {
        self.terrain_base + index
    }

    /// Returns the global image index for one terrain lightmap chunk.
    pub(crate) fn lightmap_index(&self, index: usize) -> usize {
        self.lightmap_base + index
    }

    /// Returns the global image index for one sky cloud texture.
    pub(crate) fn sky_index(&self, index: usize) -> usize {
        self.sky_base + index
    }

    /// Returns the number of images including the white fallback.
    pub(crate) fn len(&self) -> usize {
        self.images.len()
    }

    /// Consumes the table and returns the upload-ready image list.
    pub(crate) fn into_images(self) -> Vec<Image> {
        self.images
    }
}

/// Appends converted display-space images for one texture slice.
fn append_textures(images: &mut Vec<Image>, textures: &[SceneTexture]) {
    for texture in textures {
        images.push(texture_to_image(texture));
    }
}
