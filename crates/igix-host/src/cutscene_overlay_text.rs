//! CPU text rasterization for retail bitmap-font cutscene overlay labels.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::render::render_resource::{TextureDimension, TextureFormat};
use igix_world::{BitmapFontGlyph, BitmapFontScene, Rgba8};

use crate::cutscene_filter_line::image_extent;

/// Retail primitive colour divisor for textual overlay vertex colours.
const PRIMITIVE_COLOR_DIVISOR: f32 = 128.0;

/// Shear applied toward the top of each glyph for synthetic italic styling.
const ITALIC_SHEAR_PER_PIXEL: f32 = 0.25;

/// Opacity applied to synthetic dark outline coverage.
const SYNTHETIC_OUTLINE_ALPHA: f32 = 0.8;

/// RGB colour applied to rasterized bitmap text before primitive scaling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BitmapTextColor {
    /// Red primitive colour byte.
    pub(crate) red: u8,

    /// Green primitive colour byte.
    pub(crate) green: u8,

    /// Blue primitive colour byte.
    pub(crate) blue: u8,
}

impl BitmapTextColor {
    /// Builds a uniform grey primitive colour from one byte value.
    pub(crate) const fn grey(value: u8) -> Self {
        Self {
            red: value,
            green: value,
            blue: value,
        }
    }
}

/// Optional synthetic styling applied while rasterizing bitmap text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BitmapTextStyle {
    /// Thicken glyph strokes with a one-pixel horizontal duplicate pass.
    pub(crate) bold: bool,

    /// Slant glyph columns rightward toward the top.
    pub(crate) italic: bool,

    /// Draw a one-pixel dark outline behind glyph coverage.
    pub(crate) outline: bool,
}

impl BitmapTextStyle {
    /// Retail camera-overlay label style with baked font glyph outline only.
    pub(crate) const RETAIL: Self = Self {
        bold: false,
        italic: false,
        outline: false,
    };
}

/// Rasterized single-line bitmap text and its offset from the pen origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RenderedBitmapText {
    /// Output image width in pixels.
    pub(crate) width: u32,

    /// Output image height in pixels.
    pub(crate) height: u32,

    /// Horizontal offset of the image's left edge from the pen origin.
    pub(crate) origin_x: i32,

    /// Vertical offset of the image's top edge from the pen origin.
    pub(crate) origin_y: i32,

    /// Non-premultiplied display-space RGBA pixels in row-major order.
    pub(crate) pixels: Vec<Rgba8>,
}

impl RenderedBitmapText {
    /// Rasterizes one single-line overlay label using a decoded bitmap font.
    pub(crate) fn render(
        font: &BitmapFontScene,
        text: &str,
        color: BitmapTextColor,
        style: BitmapTextStyle,
    ) -> Self {
        let placements = layout_glyphs(font, text, style);
        let bounds = text_bounds(&placements, style);
        let width = (bounds.max_x - bounds.min_x).max(1) as u32;
        let height = (bounds.max_y - bounds.min_y).max(1) as u32;
        let blank = Rgba8 {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0,
        };
        let mut pixels = vec![blank; (width as usize) * (height as usize)];
        let mut canvas = PixelCanvas {
            pixels: &mut pixels,
            width,
            height,
            origin_x: bounds.min_x,
            origin_y: bounds.min_y,
        };

        for placement in &placements {
            draw_glyph(&mut canvas, font, placement, color, style);
        }

        Self {
            width,
            height,
            origin_x: bounds.min_x,
            origin_y: bounds.min_y,
            pixels,
        }
    }

    /// Converts the rasterized pixels into a display-space UI image.
    pub(crate) fn into_image(self) -> Image {
        let mut data = Vec::with_capacity(self.pixels.len() * 4);

        for pixel in self.pixels {
            data.extend_from_slice(&[pixel.red, pixel.green, pixel.blue, pixel.alpha]);
        }

        let extent = image_extent(self.width.max(1), self.height.max(1));
        let mut image = Image::new(
            extent,
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );

        image.sampler = ImageSampler::nearest();

        image
    }
}

/// Returns a transparent one-pixel placeholder image for hidden label nodes.
pub(crate) fn transparent_label_image() -> Image {
    RenderedBitmapText {
        width: 1,
        height: 1,
        origin_x: 0,
        origin_y: 0,
        pixels: vec![Rgba8 {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0,
        }],
    }
    .into_image()
}

/// One glyph's decoded placement relative to the text pen origin.
struct GlyphPlacement<'a> {
    /// Decoded glyph record.
    glyph: &'a BitmapFontGlyph,

    /// Left edge of the glyph cell relative to the pen origin.
    x: i32,

    /// Top edge of the glyph cell relative to the pen origin.
    y: i32,
}

/// Lays out all mapped glyphs of one text string from the left pen origin.
fn layout_glyphs<'a>(
    font: &'a BitmapFontScene,
    text: &str,
    _style: BitmapTextStyle,
) -> Vec<GlyphPlacement<'a>> {
    let mut placements = Vec::new();
    let mut pen_x = 0_i32;

    for byte in text.bytes() {
        if let Some(glyph) = font.glyph_for_byte(byte) {
            placements.push(GlyphPlacement {
                glyph,
                x: pen_x + i32::from(glyph.bearing_x),
                y: i32::from(glyph.bearing_y),
            });
        }

        pen_x += i32::from(font.advance_for_byte(byte));
    }

    placements
}

/// Horizontal and vertical extents of placed glyphs relative to the pen origin.
struct TextBounds {
    /// Leftmost covered pixel column.
    min_x: i32,

    /// Topmost covered pixel row.
    min_y: i32,

    /// Exclusive right edge of the raster bounds.
    max_x: i32,

    /// Exclusive bottom edge of the raster bounds.
    max_y: i32,
}

/// Computes the raster bounds around all placed glyphs including style padding.
fn text_bounds(placements: &[GlyphPlacement<'_>], style: BitmapTextStyle) -> TextBounds {
    let mut min_x = 0;
    let mut min_y = 0;
    let mut max_x = 1;
    let mut max_y = 1;
    let pad = i32::from(style.outline);
    let bold_extra = i32::from(style.bold);

    for placement in placements {
        let glyph = placement.glyph;
        let width = i32::from(glyph.cell_width);
        let height = i32::from(glyph.cell_height);
        let italic_extra = if style.italic {
            italic_max_shift(glyph.cell_height)
        } else {
            0
        };

        min_x = min_x.min(placement.x - pad);
        min_y = min_y.min(placement.y - pad);
        max_x = max_x.max(placement.x + width + bold_extra + italic_extra + pad);
        max_y = max_y.max(placement.y + height + pad);
    }

    TextBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

/// Non-premultiplied RGBA source colour sampled for one glyph pixel.
#[derive(Debug, Clone, Copy)]
struct BlendColor {
    /// Linear display red channel in zero-to-one units.
    red: f32,

    /// Linear display green channel in zero-to-one units.
    green: f32,

    /// Linear display blue channel in zero-to-one units.
    blue: f32,

    /// Source coverage alpha in zero-to-one units.
    alpha: f32,
}

/// Mutable destination canvas for compositing glyph pixels.
struct PixelCanvas<'a> {
    /// Non-premultiplied destination pixels.
    pixels: &'a mut [Rgba8],

    /// Canvas width in pixels.
    width: u32,

    /// Canvas height in pixels.
    height: u32,

    /// Horizontal canvas coordinate of the text pen origin.
    origin_x: i32,

    /// Vertical canvas coordinate of the text pen origin.
    origin_y: i32,
}

impl PixelCanvas<'_> {
    /// Composites one source colour over a canvas pixel when inside bounds.
    fn blend(&mut self, x: i32, y: i32, color: BlendColor) {
        let canvas_x = x - self.origin_x;
        let canvas_y = y - self.origin_y;

        if canvas_x < 0
            || canvas_y < 0
            || canvas_x >= self.width as i32
            || canvas_y >= self.height as i32
        {
            return;
        }

        let index = (canvas_y as u32 * self.width + canvas_x as u32) as usize;
        let destination = &mut self.pixels[index];
        let source_alpha = color.alpha.clamp(0.0, 1.0);

        if source_alpha <= 0.0 {
            return;
        }

        let destination_alpha = f32::from(destination.alpha) / 255.0;
        let out_alpha = source_alpha + destination_alpha * (1.0 - source_alpha);

        if out_alpha <= 0.0 {
            return;
        }

        let destination_weight = destination_alpha * (1.0 - source_alpha);
        let out_red = (color.red * source_alpha
            + f32::from(destination.red) / 255.0 * destination_weight)
            / out_alpha;
        let out_green = (color.green * source_alpha
            + f32::from(destination.green) / 255.0 * destination_weight)
            / out_alpha;
        let out_blue = (color.blue * source_alpha
            + f32::from(destination.blue) / 255.0 * destination_weight)
            / out_alpha;

        *destination = Rgba8 {
            red: quantize_channel(out_red),
            green: quantize_channel(out_green),
            blue: quantize_channel(out_blue),
            alpha: quantize_channel(out_alpha),
        };
    }
}

/// Draws one placed glyph including optional outline, bold and italic styling.
fn draw_glyph(
    canvas: &mut PixelCanvas<'_>,
    font: &BitmapFontScene,
    placement: &GlyphPlacement<'_>,
    color: BitmapTextColor,
    style: BitmapTextStyle,
) {
    let glyph = placement.glyph;

    for sy in 0..i32::from(glyph.cell_height) {
        let italic_shift = if style.italic {
            italic_shift(glyph.cell_height, sy)
        } else {
            0
        };

        for sx in 0..i32::from(glyph.cell_width) {
            let Some(source) = sample_glyph_pixel(font, glyph, sx as u16, sy as u16) else {
                continue;
            };
            let alpha = f32::from(source.alpha) / 255.0;

            if alpha <= 0.0 {
                continue;
            }

            let dest_x = placement.x + sx + italic_shift;
            let dest_y = placement.y + sy;

            if style.outline {
                draw_glyph_outline(canvas, dest_x, dest_y, alpha);
            }

            draw_glyph_fill(canvas, dest_x, dest_y, source, color, alpha, style.bold);
        }
    }
}

/// Draws the dark eight-neighbour outline around one covered glyph pixel.
fn draw_glyph_outline(canvas: &mut PixelCanvas<'_>, x: i32, y: i32, alpha: f32) {
    let color = BlendColor {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: alpha * SYNTHETIC_OUTLINE_ALPHA,
    };

    for offset_y in -1..=1 {
        for offset_x in -1..=1 {
            if offset_x == 0 && offset_y == 0 {
                continue;
            }

            canvas.blend(x + offset_x, y + offset_y, color);
        }
    }
}

/// Draws one scaled glyph source pixel and optional bold duplicate column.
fn draw_glyph_fill(
    canvas: &mut PixelCanvas<'_>,
    x: i32,
    y: i32,
    source: Rgba8,
    color: BitmapTextColor,
    alpha: f32,
    bold: bool,
) {
    let scale = |channel: u8, tint: u8| {
        f32::from(channel) * f32::from(tint) / PRIMITIVE_COLOR_DIVISOR / 255.0
    };
    let blend = BlendColor {
        red: scale(source.red, color.red),
        green: scale(source.green, color.green),
        blue: scale(source.blue, color.blue),
        alpha,
    };

    for dx in 0..=i32::from(bold) {
        canvas.blend(x + dx, y, blend);
    }
}

/// Samples one glyph-cell source pixel through its atlas UV rectangle.
fn sample_glyph_pixel(
    font: &BitmapFontScene,
    glyph: &BitmapFontGlyph,
    sx: u16,
    sy: u16,
) -> Option<Rgba8> {
    let cell_width = f32::from(glyph.cell_width.max(1));
    let cell_height = f32::from(glyph.cell_height.max(1));
    let u = glyph.min_u + (f32::from(sx) + 0.5) * (glyph.max_u - glyph.min_u) / cell_width;
    let v = glyph.min_v + (f32::from(sy) + 0.5) * (glyph.max_v - glyph.min_v) / cell_height;
    let atlas_width = font.texture.width as f32;
    let atlas_height = font.texture.height as f32;

    if atlas_width <= 0.0 || atlas_height <= 0.0 {
        return None;
    }

    let texel_x = (u * atlas_width).floor().clamp(0.0, atlas_width - 1.0) as u32;
    let texel_y = (v * atlas_height).floor().clamp(0.0, atlas_height - 1.0) as u32;

    font.texture.pixel(texel_x, texel_y)
}

/// Converts a normalized channel value to a rounded byte.
fn quantize_channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Returns the largest horizontal italic shear shift for a glyph cell height.
fn italic_max_shift(cell_height: u16) -> i32 {
    let last_row = i32::from(cell_height).saturating_sub(1);

    (last_row as f32 * ITALIC_SHEAR_PER_PIXEL).round() as i32
}

/// Returns the horizontal italic shear offset for one glyph source row.
fn italic_shift(cell_height: u16, row: i32) -> i32 {
    let top_row = (i32::from(cell_height).saturating_sub(1) - row).max(0);

    (top_row as f32 * ITALIC_SHEAR_PER_PIXEL).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_world::{SceneTexture, TextureSampler};

    /// Builds an atlas texture with a white filled rectangle in the top-left cell.
    fn solid_texture(
        cell_width: u16,
        cell_height: u16,
        atlas_width: u32,
        atlas_height: u32,
    ) -> SceneTexture {
        let transparent = Rgba8 {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0,
        };
        let white = Rgba8::opaque(255, 255, 255);
        let mut pixels = vec![transparent; (atlas_width * atlas_height) as usize];

        for index in 0..usize::try_from(atlas_width * atlas_height).unwrap_or(0) {
            let x = index as u32 % atlas_width;
            let y = index as u32 / atlas_width;

            if x < u32::from(cell_width) && y < u32::from(cell_height) {
                pixels[index] = white;
            }
        }

        SceneTexture::new(
            "test-font".to_owned(),
            atlas_width,
            atlas_height,
            pixels,
            TextureSampler::sprite(),
        )
        .has_alpha(true)
        .build()
    }

    /// Builds a synthetic bitmap font with one white glyph rectangle.
    fn synthetic_font(
        cell_width: u16,
        cell_height: u16,
        atlas_width: u32,
        atlas_height: u32,
    ) -> BitmapFontScene {
        let texture = solid_texture(cell_width, cell_height, atlas_width, atlas_height);
        let mut character_map = vec![0_u8; 256];

        character_map[usize::from(b'A')] = 1;

        BitmapFontScene {
            texture,
            glyphs: vec![BitmapFontGlyph {
                min_u: 0.0,
                min_v: 0.0,
                max_u: f32::from(cell_width) / atlas_width as f32,
                max_v: f32::from(cell_height) / atlas_height as f32,
                cell_width,
                cell_height,
                advance: i16::try_from(cell_width).unwrap_or(i16::MAX) + 1,
                bearing_x: 0,
                bearing_y: 0,
            }],
            character_map,
            default_advance: 2,
            default_cell_width: cell_width,
            default_cell_height: cell_height,
            fixed_width: false,
        }
    }

    /// Renders one glyph using the supplied synthetic style flags.
    fn styled(font: &BitmapFontScene, style: BitmapTextStyle) -> RenderedBitmapText {
        RenderedBitmapText::render(font, "A", BitmapTextColor::grey(128), style)
    }

    #[test]
    fn bitmap_text_applies_retail_grey_scale_and_advance() {
        let font = synthetic_font(2, 2, 4, 4);
        let rendered = RenderedBitmapText::render(
            &font,
            "AA",
            BitmapTextColor::grey(100),
            BitmapTextStyle::RETAIL,
        );

        assert_eq!((rendered.width, rendered.height), (5, 2));
        assert_eq!((rendered.origin_x, rendered.origin_y), (0, 0));
        assert_eq!(
            rendered.pixels[0],
            Rgba8 {
                red: 199,
                green: 199,
                blue: 199,
                alpha: 255,
            }
        );
        assert_eq!(rendered.pixels[2].alpha, 0);
    }

    #[test]
    fn bitmap_text_style_flags_thicken_slant_and_outline_glyphs() {
        let font = synthetic_font(2, 5, 8, 8);
        let regular = styled(&font, BitmapTextStyle::RETAIL);
        let bold = styled(
            &font,
            BitmapTextStyle {
                bold: true,
                ..BitmapTextStyle::RETAIL
            },
        );
        let italic = styled(
            &font,
            BitmapTextStyle {
                italic: true,
                ..BitmapTextStyle::RETAIL
            },
        );
        let outline = styled(
            &font,
            BitmapTextStyle {
                outline: true,
                ..BitmapTextStyle::RETAIL
            },
        );

        assert_eq!(regular.width, 2);
        assert_eq!(bold.width, 3);
        assert!(bold.pixels[1].alpha > 0);
        assert_eq!(italic.width, 3);
        assert_eq!(italic.pixels[0].alpha, 0);
        assert_eq!(italic.pixels[2].alpha, 255);
        assert_eq!(italic.pixels[4 * 3].alpha, 255);
        assert_eq!(italic.pixels[4 * 3 + 2].alpha, 0);
        assert_eq!((outline.origin_x, outline.origin_y), (-1, -1));
        assert_eq!(
            outline.pixels[0],
            Rgba8 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 204,
            }
        );
    }
}
