//! Image table construction, atlas packing and global texture-index offsets.

use bevy::image::Image;
use igix_world::{Rgba8, SceneTexture, TextureSampler, WorldScene};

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

    /// Global image index of the packed model base-texture atlas.
    model_atlas: usize,

    /// UV transforms for the white page followed by each model texture page.
    model_atlas_uvs: Vec<TextureAtlasUv>,

    /// Global image index of the packed object lightmap atlas.
    object_lightmap_atlas: usize,

    /// UV transforms for each object lightmap page.
    object_lightmap_uvs: Vec<TextureAtlasUv>,

    /// Global image index of the first terrain atlas texture.
    terrain_base: usize,

    /// Global image index of the first lightmap chunk texture.
    lightmap_base: usize,

    /// Global image index of the first sky cloud texture.
    sky_base: usize,

    /// Uploaded effect art image indices and frame metadata.
    effect_art: EffectArtImagePlan,
}

impl TextureTable {
    /// Converts all scene texture families into display-space images.
    pub(crate) fn build(world: &WorldScene) -> Self {
        let effect_image_count = world.effect_art.sprites.len()
            + world.effect_art.decals.len()
            + usize::from(world.effect_art.snow.is_some());
        let total = 3
            + world.terrain_textures.len()
            + world.lightmap_textures.len()
            + world.sky.textures.len()
            + effect_image_count;
        let mut images = Vec::with_capacity(total);

        images.push(white_image());

        let terrain_base = images.len();

        append_textures(&mut images, &world.terrain_textures);

        let lightmap_base = images.len();

        append_textures(&mut images, &world.lightmap_textures);

        let sky_base = images.len();

        append_textures(&mut images, &world.sky.textures);

        let object_pages: Vec<&SceneTexture> = world.object_lightmap_textures.iter().collect();
        let PackedAtlas {
            texture: object_atlas,
            uvs: object_lightmap_uvs,
        } = pack_atlas(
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
        let mut model_pages = Vec::with_capacity(world.model_textures.len() + 1);

        model_pages.push(&white_page);
        model_pages.extend(world.model_textures.iter());

        let PackedAtlas {
            texture: model_atlas,
            uvs: model_atlas_uvs,
        } = pack_atlas(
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
            model_atlas: model_atlas_index,
            model_atlas_uvs,
            object_lightmap_atlas,
            object_lightmap_uvs,
            terrain_base,
            lightmap_base,
            sky_base,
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
    let mut sprites = Vec::with_capacity(world.effect_art.sprites.len());

    for sprite in &world.effect_art.sprites {
        let image_index = images.len();

        images.push(texture_to_image_with_max_mip_levels(&sprite.texture, 1));

        sprites.push(EffectSpriteImagePlan {
            file_name: sprite.file_name.clone(),
            image_index,
            frames: sprite.frames.clone(),
        });
    }

    let mut decals = Vec::with_capacity(world.effect_art.decals.len());

    for decal in &world.effect_art.decals {
        let image_index = images.len();

        images.push(texture_to_image(decal));
        decals.push(EffectDecalImagePlan {
            name: decal.name.clone(),
            image_index,
        });
    }

    let snow = world.effect_art.snow.as_ref().map(|texture| {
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

/// Opaque white atlas page pixel.
const WHITE_PIXEL: Rgba8 = Rgba8::opaque(255, 255, 255);

/// Opaque black atlas background pixel.
const BLACK_PIXEL: Rgba8 = Rgba8::opaque(0, 0, 0);

/// Padded top-left pixel coordinate of one source page inside an atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AtlasPlacement {
    /// Horizontal offset of the padded block in atlas pixels.
    x: u32,

    /// Vertical offset of the padded block in atlas pixels.
    y: u32,
}

/// Shelf-packed atlas dimensions and page placements.
struct AtlasLayout {
    /// Padded block top-left corner per source page.
    placements: Vec<AtlasPlacement>,

    /// Final power-of-two atlas height.
    height: u32,
}

/// Packed atlas texture paired with each source page's UV transform.
struct PackedAtlas {
    /// Combined atlas texture containing every non-empty page.
    texture: SceneTexture,

    /// UV transforms aligned with the input page order.
    uvs: Vec<TextureAtlasUv>,
}

/// Builds one opaque white scene texture used as an atlas page.
fn white_page_texture() -> SceneTexture {
    white_atlas_texture("white_page", TextureSampler::terrain())
}

/// Builds a 1x1 opaque white texture for an empty atlas fallback.
fn white_atlas_texture(name: &str, sampler: TextureSampler) -> SceneTexture {
    SceneTexture::builder()
        .name(name.to_owned())
        .width(1)
        .height(1)
        .pixels(vec![WHITE_PIXEL])
        .sampler(sampler)
        .build()
}

/// Packs pages into one atlas with replicated edge padding.
fn pack_atlas(
    pages: &[&SceneTexture],
    initial_width: u32,
    name: &str,
    sampler: TextureSampler,
    wrap_edges: bool,
) -> PackedAtlas {
    if pages.is_empty() {
        return PackedAtlas {
            texture: white_atlas_texture(name, sampler),
            uvs: Vec::new(),
        };
    }

    let padding = ATLAS_PADDING;
    let width = initial_width.max(max_page_width(pages, padding));
    let width = width.next_power_of_two();
    let layout = build_atlas_layout(pages, width, padding);
    let mut pixels = vec![BLACK_PIXEL; (width * layout.height) as usize];
    let mut uvs = Vec::with_capacity(pages.len());

    for (index, texture) in pages.iter().enumerate() {
        if texture.width == 0 || texture.height == 0 {
            uvs.push(TextureAtlasUv {
                offset_u: 0.0,
                offset_v: 0.0,
                scale_u: 0.0,
                scale_v: 0.0,
            });

            continue;
        }

        let block = layout.placements[index];

        write_atlas_page(&mut pixels, width, texture, block, padding, wrap_edges);
        uvs.push(page_uv(block, texture, width, layout.height, padding));
    }

    let atlas = SceneTexture::builder()
        .name(name.to_owned())
        .width(width)
        .height(layout.height)
        .pixels(pixels)
        .sampler(sampler)
        .build();

    PackedAtlas {
        texture: atlas,
        uvs,
    }
}

/// Returns the widest aligned padded page width.
fn max_page_width(pages: &[&SceneTexture], padding: u32) -> u32 {
    pages
        .iter()
        .map(|texture| align_up(texture.width + padding * 2, ATLAS_ALIGNMENT))
        .max()
        .unwrap_or(1)
}

/// Rounds a dimension up to the next atlas alignment boundary.
fn align_up(value: u32, alignment: u32) -> u32 {
    value.div_ceil(alignment) * alignment
}

/// Sorts pages and computes shelf placements and power-of-two height.
fn build_atlas_layout(pages: &[&SceneTexture], width: u32, padding: u32) -> AtlasLayout {
    let mut order: Vec<usize> = (0..pages.len()).collect();

    order.sort_by(|&left, &right| {
        let left_texture = pages[left];
        let right_texture = pages[right];

        right_texture
            .height
            .cmp(&left_texture.height)
            .then(right_texture.width.cmp(&left_texture.width))
            .then(left.cmp(&right))
    });

    let mut placements = vec![AtlasPlacement { x: 0, y: 0 }; pages.len()];
    let mut cursor_x = 0_u32;
    let mut cursor_y = 0_u32;
    let mut row_height = 0_u32;

    for &index in &order {
        let texture = pages[index];
        let page_width = align_up(texture.width + padding * 2, ATLAS_ALIGNMENT);
        let page_height = align_up(texture.height + padding * 2, ATLAS_ALIGNMENT);

        if cursor_x + page_width > width {
            cursor_x = 0;
            cursor_y += row_height;
            row_height = 0;
        }

        placements[index] = AtlasPlacement {
            x: cursor_x,
            y: cursor_y,
        };
        cursor_x += page_width;
        row_height = row_height.max(page_height);
    }

    let height = (cursor_y + row_height).max(1).next_power_of_two();

    AtlasLayout { placements, height }
}

/// Copies one page with wrapped or clamped edges across its aligned atlas block.
fn write_atlas_page(
    pixels: &mut [Rgba8],
    atlas_width: u32,
    texture: &SceneTexture,
    block: AtlasPlacement,
    padding: u32,
    wrap_edges: bool,
) {
    let block_width = align_up(texture.width + padding * 2, ATLAS_ALIGNMENT);
    let block_height = align_up(texture.height + padding * 2, ATLAS_ALIGNMENT);
    let block_x = block.x;
    let block_y = block.y;

    for dy in 0..block_height {
        let source_y = source_coordinate(dy, padding, texture.height, wrap_edges);

        for dx in 0..block_width {
            let source_x = source_coordinate(dx, padding, texture.width, wrap_edges);
            let pixel = texture.pixel(source_x, source_y).unwrap_or(BLACK_PIXEL);
            let atlas_x = block_x + dx;
            let atlas_y = block_y + dy;

            pixels[(atlas_y * atlas_width + atlas_x) as usize] = pixel;
        }
    }
}

/// Maps one padded page coordinate to a wrapped or clamped source coordinate.
fn source_coordinate(coordinate: u32, padding: u32, extent: u32, wrap: bool) -> u32 {
    if wrap {
        let signed = coordinate as i64 - i64::from(padding);
        let extent = i64::from(extent);

        return signed.rem_euclid(extent) as u32;
    }

    coordinate.saturating_sub(padding).min(extent - 1)
}

/// Builds one page's normalized UV transform inside the atlas.
fn page_uv(
    block: AtlasPlacement,
    texture: &SceneTexture,
    atlas_width: u32,
    atlas_height: u32,
    padding: u32,
) -> TextureAtlasUv {
    let page_x = block.x + padding;
    let page_y = block.y + padding;

    TextureAtlasUv {
        offset_u: page_x as f32 / atlas_width as f32,
        offset_v: page_y as f32 / atlas_height as f32,
        scale_u: texture.width as f32 / atlas_width as f32,
        scale_v: texture.height as f32 / atlas_height as f32,
    }
}
