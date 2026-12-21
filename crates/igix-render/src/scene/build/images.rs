//! Image table construction, atlas packing and global texture-index offsets.

use bevy::image::Image;
use igix_world::{SceneTexture, TextureSampler, WorldScene};

use crate::image::{texture_to_image, texture_to_image_with_max_mip_levels, white_image};
use crate::scene::data::{EffectArtImagePlan, EffectDecalImagePlan, EffectSpriteImagePlan};

/// Horizontal atlas width for packed object lightmap pages.
const OBJECT_LIGHTMAP_ATLAS_WIDTH: u32 = 1024;

/// Horizontal atlas width for packed model base-texture pages.
const MODEL_ATLAS_WIDTH: u32 = 2048;

/// Replicated border padding in pixels around each packed atlas page.
const ATLAS_PADDING: u32 = 8;

/// Atlas block alignment matching the padding so coarse mip blocks stay per-page.
const ATLAS_ALIGNMENT: u32 = 8;

/// Maximum atlas mip levels whose filtering footprint stays inside one block.
const ATLAS_MIP_LEVELS: u32 = 4;

/// Normalized UV transform mapping one page's UVs into a shared atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextureAtlasUv {
    /// Atlas U offset for page coordinate zero.
    pub(crate) offset_u: f32,

    /// Atlas V offset for page coordinate zero.
    pub(crate) offset_v: f32,

    /// Atlas U scale applied to page U coordinates.
    pub(crate) scale_u: f32,

    /// Atlas V scale applied to page V coordinates.
    pub(crate) scale_v: f32,
}

/// Upload-ready image table with index offsets for each scene texture family.
#[derive(Debug)]
pub(crate) struct TextureTable {
    /// Image assets in upload order; zero is the white fallback.
    images: Vec<Image>,

    /// Global image index of the first terrain atlas texture.
    terrain_base: usize,

    /// Global image index of the first lightmap chunk texture.
    lightmap_base: usize,

    /// Global image index of the first sky cloud texture.
    sky_base: usize,

    /// Global image index of the packed model base-texture atlas.
    model_atlas: usize,

    /// UV transforms for the white page followed by each model texture page.
    model_atlas_uvs: Vec<TextureAtlasUv>,

    /// Global image index of the packed object lightmap atlas.
    object_lightmap_atlas: usize,

    /// UV transforms for each object lightmap page.
    object_lightmap_uvs: Vec<TextureAtlasUv>,

    /// Uploaded effect art image indices and frame metadata.
    effect_art: EffectArtImagePlan,
}

mod atlas;

use atlas::{PackedAtlas, white_page_texture};

impl TextureTable {
    /// Converts all scene texture families into display-space images.
    pub(crate) fn build(world: &WorldScene) -> Self {
        let effect_image_count = world.presentation.effect_art.image_count();
        let total = 3
            + world.geometry.terrain_textures.len()
            + world.geometry.lightmap_textures.len()
            + world.presentation.sky.dome_environment.textures.len()
            + effect_image_count;
        let mut images = Vec::with_capacity(total);

        images.push(white_image());

        let terrain_base = images.len();

        append_textures(&mut images, &world.geometry.terrain_textures);

        let lightmap_base = images.len();

        append_textures(&mut images, &world.geometry.lightmap_textures);

        let sky_base = images.len();

        append_textures(
            &mut images,
            &world.presentation.sky.dome_environment.textures,
        );

        let object_pages: Vec<&SceneTexture> =
            world.geometry.object_lightmap_textures.iter().collect();
        let PackedAtlas {
            texture: object_atlas,
            uvs: object_lightmap_uvs,
        } = PackedAtlas::pack(
            &object_pages,
            OBJECT_LIGHTMAP_ATLAS_WIDTH,
            "object_lightmap_atlas",
            TextureSampler::terrain(),
            false,
        );
        let object_lightmap_atlas = images.len();

        images.push(texture_to_image_with_max_mip_levels(
            &object_atlas,
            ATLAS_MIP_LEVELS,
        ));

        let white_page = white_page_texture();
        let mut model_pages = Vec::with_capacity(world.geometry.model_textures.len() + 1);

        model_pages.push(&white_page);
        model_pages.extend(world.geometry.model_textures.iter());

        let PackedAtlas {
            texture: model_atlas,
            uvs: model_atlas_uvs,
        } = PackedAtlas::pack(
            &model_pages,
            MODEL_ATLAS_WIDTH,
            "model_atlas",
            TextureSampler::terrain(),
            true,
        );
        let model_atlas_index = images.len();

        images.push(texture_to_image_with_max_mip_levels(
            &model_atlas,
            ATLAS_MIP_LEVELS,
        ));

        let effect_art = append_effect_art(&mut images, world);

        Self {
            images,
            terrain_base,
            lightmap_base,
            sky_base,
            model_atlas: model_atlas_index,
            model_atlas_uvs,
            object_lightmap_atlas,
            object_lightmap_uvs,
            effect_art,
        }
    }

    /// Returns the global image index of the packed model base-texture atlas.
    pub(crate) fn model_atlas_index(&self) -> usize {
        self.model_atlas
    }

    /// Returns atlas UVs for an optional model texture, falling back to white.
    pub(crate) fn model_atlas_uv(&self, index: Option<usize>) -> TextureAtlasUv {
        let page = index.map_or(0, |index| index + 1);

        self.model_atlas_uvs
            .get(page)
            .copied()
            .unwrap_or(TextureAtlasUv {
                offset_u: 0.0,
                offset_v: 0.0,
                scale_u: 1.0,
                scale_v: 1.0,
            })
    }

    /// Returns the global image index of the packed object lightmap atlas.
    pub(crate) fn object_lightmap_atlas_index(&self) -> usize {
        self.object_lightmap_atlas
    }

    /// Returns the atlas UV transform for one decoded object lightmap page.
    pub(crate) fn object_lightmap_uv(&self, index: usize) -> Option<TextureAtlasUv> {
        self.object_lightmap_uvs.get(index).copied()
    }

    /// Returns the base global image index of terrain atlas textures.
    pub(crate) fn terrain_base(&self) -> usize {
        self.terrain_base
    }

    /// Returns the base global image index of terrain lightmap textures.
    pub(crate) fn lightmap_base(&self) -> usize {
        self.lightmap_base
    }

    /// Returns the global image index for one sky cloud texture.
    pub(crate) fn sky_index(&self, index: usize) -> usize {
        self.sky_base + index
    }

    /// Returns the uploaded effect art plan with global image indices.
    pub(crate) fn effect_art(&self) -> EffectArtImagePlan {
        self.effect_art.clone()
    }

    /// Returns the number of images including the white fallback and atlases.
    pub(crate) fn len(&self) -> usize {
        self.images.len()
    }

    /// Consumes the table and returns the upload-ready image list.
    pub(crate) fn into_images(self) -> Vec<Image> {
        self.images
    }
}

/// Appends decoded effect sprites, decals and snow textures to the image table.
fn append_effect_art(images: &mut Vec<Image>, world: &WorldScene) -> EffectArtImagePlan {
    let mut sprites = Vec::with_capacity(world.presentation.effect_art.sprites.len());

    for sprite in &world.presentation.effect_art.sprites {
        let image_index = images.len();

        images.push(texture_to_image_with_max_mip_levels(&sprite.texture, 1));

        sprites.push(EffectSpriteImagePlan {
            file_name: sprite.file_name.clone(),
            image_index,
            frames: sprite.frames.clone(),
        });
    }

    let mut decals = Vec::with_capacity(world.presentation.effect_art.decals.len());

    for decal in &world.presentation.effect_art.decals {
        let image_index = images.len();

        images.push(texture_to_image(decal));
        decals.push(EffectDecalImagePlan {
            name: decal.name.clone(),
            image_index,
        });
    }

    let snow = world.presentation.effect_art.snow.as_ref().map(|texture| {
        let image_index = images.len();

        images.push(texture_to_image(texture));

        image_index
    });

    EffectArtImagePlan {
        sprites,
        decals,
        snow,
    }
}

/// Appends converted display-space images for one texture slice.
fn append_textures(images: &mut Vec<Image>, textures: &[SceneTexture]) {
    for texture in textures {
        images.push(texture_to_image(texture));
    }
}
