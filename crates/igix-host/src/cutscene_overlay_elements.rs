//! Cutscene overlay label bundle and per-frame query shapes.

use bevy::ecs::query::QueryData;
use bevy::prelude::{Bundle, ImageNode, Node, Text, TextColor, TextFont, UiTransform, Visibility};

use bevy::text::{FontSize, FontSource};

use crate::cutscene_overlay::{CutsceneBitmapLabel, CutsceneOverlayPart, filter_label_color};

/// Grey text components shared by the cutscene handicam and band labels.
#[derive(Bundle)]
pub(crate) struct OverlayLabelText {
    /// Empty text node populated later by the overlay update systems.
    text: Text,

    /// Font family and fixed pixel size configured for the overlay labels.
    font: TextFont,

    /// Reference grey colour applied to both overlay labels.
    color: TextColor,
}

impl OverlayLabelText {
    /// Builds the reference grey text components shared by cutscene overlay labels.
    pub(crate) fn new(font: FontSource, overlay_font_size: f32) -> Self {
        Self {
            text: Text::default(),
            font: TextFont::from(font).with_font_size(FontSize::Px(overlay_font_size)),
            color: TextColor(filter_label_color()),
        }
    }
}

/// Mutable overlay part components updated from the active cutscene pose.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct OverlayPartQuery {
    /// Marker identifying which overlay part this entity draws.
    pub(crate) part: &'static CutsceneOverlayPart,

    /// Layout node resized or repositioned for the active overlay state.
    pub(crate) node: &'static mut Node,

    /// Visibility toggled from the active filter and letterbox state.
    pub(crate) visibility: &'static mut Visibility,
}

/// Mutable text component of the fallback band-filter label entity.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct BandLabelQuery {
    /// Label caption replaced with the active camera mode text.
    pub(crate) text: &'static mut Text,
}

/// Mutable components of one bitmap-font cutscene overlay label entity.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct BitmapLabelQuery {
    /// Cached label kind, base offset and last rendered string.
    pub(crate) label: &'static mut CutsceneBitmapLabel,

    /// Image node holding the rasterized text atlas image.
    pub(crate) image_node: &'static mut ImageNode,

    /// Layout node sized to the rendered text image.
    pub(crate) node: &'static mut Node,

    /// Translation placing the rendered image relative to its anchor.
    pub(crate) transform: &'static mut UiTransform,
}
