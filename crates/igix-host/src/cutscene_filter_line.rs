//! Reference line-filter streak table generation.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::math::UVec2;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use igix_gameplay::random::PseudoRandomState;

/// Fixed texture width covering the maximum ten line streaks per row.
pub(crate) const LINE_TABLE_WIDTH: u32 = 10;

/// Texture format bytes per streak entry (RGBA32Uint).
const LINE_ENTRY_BYTES: usize = 16;

/// Seed used by the reference `SeedRandomState` helper.
const CAMERA_FILTER_SEED: u32 = 0x1357_9bdf;

/// Scale multiplying one streak length sample into reference pixels.
const LINE_NOISE_LENGTH: f64 = 50.0;

/// Scale converting authored noise into streak density per row.
const LINE_NOISE_SPACING_SCALE: f64 = 10.0;

/// Marker for an unused streak table entry.
const LINE_ENTRY_EMPTY: u32 = u32::MAX;

/// Maximum streak count produced by the reference spacing rule.
const LINE_MAX_STREAKS: u32 = 10;

/// Per-frame line-filter row layout state uploaded to the shader.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct LineTableState {
    /// Number of screen rows carrying streak entries.
    pub(crate) rows: u32,

    /// Normalized streak alpha derived from authored noise thickness.
    pub(crate) alpha: f32,

    /// Row spacing in physical pixels.
    pub(crate) spacing: f32,
}

/// Extension constructor for the reference camera-filter PRNG.
pub(crate) trait CameraFilterRandom {
    /// Creates the reference camera-filter PRNG after its startup seed draw.
    fn camera_filter() -> Self;
}

impl CameraFilterRandom for PseudoRandomState {
    fn camera_filter() -> Self {
        let mut random = Self::seeded(CAMERA_FILTER_SEED);
        let _seed_scale = random.next_unit();

        random
    }
}

/// Builds a two-dimensional texture extent for one overlay image.
pub(crate) fn image_extent(width: u32, height: u32) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// Builds the fixed-size streak lookup image for one physical display height.
pub(crate) fn line_table_image(height: u32) -> Image {
    let extent = image_extent(LINE_TABLE_WIDTH, height.max(1));
    let data = vec![0_u8; (extent.width * extent.height) as usize * LINE_ENTRY_BYTES];
    let mut image = Image::new(
        extent,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba32Uint,
        RenderAssetUsages::default(),
    );

    image.sampler = ImageSampler::nearest();

    image
}

/// Returns the image dimensions used by one line streak table.
pub(crate) fn line_table_size(height: u32) -> UVec2 {
    UVec2::new(LINE_TABLE_WIDTH, height.max(1))
}

/// Rounds one reference filter float to the nearest integer with ties to even.
fn round_filter_float(value: f32) -> i32 {
    let floored = value.floor();
    let fraction = f64::from(value) - f64::from(floored);
    let truncated = floored as i32;

    if fraction > 0.5 {
        truncated + 1
    } else if fraction < 0.5 {
        truncated
    } else if truncated & 1 != 0 {
        truncated + 1
    } else {
        truncated
    }
}

/// Spacing and density values derived from one authored line-filter noise sample.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LineParameters {
    /// Vertical distance in reference pixels between consecutive streak rows.
    spacing: f64,

    /// Number of non-empty streak entries written per screen row.
    streak_count: u32,

    /// Normalized opacity encoded as an 8-bit reference alpha value.
    alpha_byte: u8,
}

/// Returns spacing, streak count and alpha byte for one authored noise value.
fn line_parameters(noise: f32) -> Option<LineParameters> {
    if noise <= 0.0 {
        return None;
    }

    let thickness = f64::from(noise);
    let mut spacing_value = thickness * LINE_NOISE_SPACING_SCALE;
    let mut spacing = 1.0_f64;

    if spacing_value < 1.0 {
        spacing = 1.0 / spacing_value.max(1.0e-6);
        spacing_value = 1.0;
    }

    let streak_count =
        round_filter_float(spacing_value as f32).clamp(1, LINE_MAX_STREAKS as i32) as u32;
    let alpha_byte = round_filter_float((thickness * 255.0) as f32).clamp(0, 255) as u8;

    Some(LineParameters {
        spacing,
        streak_count,
        alpha_byte,
    })
}

impl LineTableState {
    /// Generates one full frame of reference line-filter streak entries.
    pub(crate) fn build(
        noise: f32,
        display_width: f32,
        display_height: f32,
        random: &mut PseudoRandomState,
        image: &mut Image,
    ) -> Self {
        let Some(parameters) = line_parameters(noise) else {
            return Self {
                rows: 0,
                alpha: 0.0,
                spacing: 1.0,
            };
        };
        let spacing = parameters.spacing;
        let streak_count = parameters.streak_count;
        let alpha_byte = parameters.alpha_byte;

        if display_width <= 0.0 || display_height <= 0.0 {
            return Self::default();
        }

        let Some(data) = image.data.as_mut() else {
            return Self::default();
        };
        let max_rows = image.texture_descriptor.size.height;
        let mut rows = 0_u32;
        let mut y = 0.0_f64;
        let mut next_y = y + spacing;

        while next_y <= f64::from(display_height) && rows < max_rows {
            write_streak_row(data, rows, streak_count, display_width, random);

            rows += 1;
            y = next_y;
            next_y = y + spacing;
        }

        Self {
            rows,
            alpha: f32::from(alpha_byte) / 255.0,
            spacing: spacing as f32,
        }
    }
}

/// Fills all streak entries for one screen row and terminates the list.
fn write_streak_row(
    data: &mut [u8],
    row: u32,
    streak_count: u32,
    display_width: f32,
    random: &mut PseudoRandomState,
) {
    let row_start = row as usize * LINE_TABLE_WIDTH as usize * LINE_ENTRY_BYTES;

    for streak in 0..streak_count {
        let corner_x_one = (random.next_unit() * f64::from(display_width)) as f32;
        let grey = round_filter_float((random.next_unit() * 255.0) as f32).clamp(0, 255) as u32;
        let length = (random.next_unit() * LINE_NOISE_LENGTH) as f32;
        let corner_x_two = (corner_x_one + length).min(display_width);
        let entry = row_start + streak as usize * LINE_ENTRY_BYTES;

        write_entry(
            data,
            entry,
            corner_x_one.to_bits(),
            corner_x_two.to_bits(),
            grey,
        );
    }

    if streak_count < LINE_TABLE_WIDTH {
        let entry = row_start + streak_count as usize * LINE_ENTRY_BYTES;

        write_entry(data, entry, LINE_ENTRY_EMPTY, 0, 0);
    }
}

/// Writes one RGBA32Uint streak entry into little-endian image bytes.
fn write_entry(data: &mut [u8], offset: usize, corner_x_one: u32, corner_x_two: u32, grey: u32) {
    if offset + LINE_ENTRY_BYTES > data.len() {
        return;
    }

    data[offset..offset + 4].copy_from_slice(&corner_x_one.to_le_bytes());
    data[offset + 4..offset + 8].copy_from_slice(&corner_x_two.to_le_bytes());
    data[offset + 8..offset + 12].copy_from_slice(&grey.to_le_bytes());
    data[offset + 12..offset + 16].copy_from_slice(&0_u32.to_le_bytes());
}
