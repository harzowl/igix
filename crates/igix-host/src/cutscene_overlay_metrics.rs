//! Font metrics and reference layout box sizing for cutscene overlay labels.

use bevy::prelude::Val2;

use crate::cutscene_filter::handicam_timecode;

/// Embedded Arimo font bytes used to derive cutscene overlay layout metrics.
const ARIMO_FONT_BYTES: &[u8] = include_bytes!("runtime/fonts/arimo.ttf");

/// Reference handicam font width in logical pixels from engine configuration.
const HANDICAM_FONT_WIDTH_PX: f32 = 117.0;

/// Reference handicam font height in logical pixels from engine configuration.
const HANDICAM_FONT_HEIGHT_PX: f32 = 20.0;

/// Returns the reference top-left translation that fits the handicam text box inside its corner anchor.
pub(crate) fn handicam_text_translation() -> Val2 {
    Val2::px(-HANDICAM_FONT_WIDTH_PX, -HANDICAM_FONT_HEIGHT_PX)
}

/// Computes the largest integer overlay font size whose embedded font metrics fit the reference font box.
///
/// The timestamp advance and line box are measured from the font tables and
/// scaled to the configured 117 by 20 pixel handicam box. Returns `None` when
/// the font lacks a usable em size, line metrics, character mapping or glyph
/// advances.
pub(crate) fn overlay_font_size_for_bytes(font_bytes: &'static [u8]) -> Option<f32> {
    let font = skrifa::Font::new(font_bytes, 0)?;
    let metrics = font.metrics();
    let units_per_em = f32::from(metrics.units_per_em);

    if units_per_em <= 0.0 {
        return None;
    }

    let line = metrics.h_line()?;
    let line_height_units =
        line.ascender.to_f32() - line.descender.to_f32() + line.line_gap.to_f32();

    if line_height_units <= 0.0 {
        return None;
    }

    let timestamp = handicam_timecode(0.0);
    let charmap = font.charmap();
    let glyph_metrics = font.glyph_metrics();
    let advance_units = timestamp.chars().try_fold(0.0_f32, |total, character| {
        let glyph = charmap.map_unicode(character)?;

        Some(total + glyph_metrics.h_advance(glyph))
    })?;

    if advance_units <= 0.0 {
        return None;
    }

    let width_size = HANDICAM_FONT_WIDTH_PX * units_per_em / advance_units;
    let height_size = HANDICAM_FONT_HEIGHT_PX * units_per_em / line_height_units;

    Some(width_size.min(height_size).floor())
}

/// Computes the embedded Arimo overlay font size from its font metrics.
pub(crate) fn overlay_font_size_px() -> f32 {
    overlay_font_size_for_bytes(ARIMO_FONT_BYTES)
        .expect("embedded Arimo font must provide cutscene overlay metrics")
}
