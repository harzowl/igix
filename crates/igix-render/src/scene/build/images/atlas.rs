//! Atlas page packing, padding and UV transform helpers.

use igix_core::Rgba8;
use igix_world::{SceneTexture, TextureSampler};

use super::TextureAtlasUv;
use super::{ATLAS_ALIGNMENT, ATLAS_PADDING};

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
pub(super) struct PackedAtlas {
    /// Combined atlas texture containing every non-empty page.
    pub(super) texture: SceneTexture,

    /// UV transforms aligned with the input page order.
    pub(super) uvs: Vec<TextureAtlasUv>,
}

/// Builds one opaque white scene texture used as an atlas page.
pub(super) fn white_page_texture() -> SceneTexture {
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

impl PackedAtlas {
    /// Packs pages into one atlas with replicated edge padding.
    pub(super) fn pack(
        pages: &[&SceneTexture],
        initial_width: u32,
        name: &str,
        sampler: TextureSampler,
        wrap_edges: bool,
    ) -> Self {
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
}
