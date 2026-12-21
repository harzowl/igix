//! Status-message icon decoding, opening animation and slot UI spawning.

use std::collections::HashMap;

use bevy::image::Image;
use bevy::prelude::{
    Assets, BackgroundColor, Color, Commands, Component, Entity, Handle, ImageNode, Node,
    NodeImageMode, Overflow, PositionType, Resource, Text, TextColor, TextFont, UiTargetCamera,
    Val, Visibility,
};
use bevy::text::{FontSize, FontSource, Justify, TextLayout};
use igix_render::RenderSceneData;

use crate::ui::{absolute_node, full_screen_node};

/// Reference status-message screen slot count.
pub(crate) const STATUS_SLOT_COUNT: usize = 24;

/// Reference status-message opening animation tick count.
const OPENING_TICKS: u64 = 9;

/// Reference status-message character reveal interval in ticks.
const REVEAL_TICK_INTERVAL: u64 = 2;

/// Reference panel reveal alpha scale.
const PANEL_ALPHA_SCALE: f32 = 0.6;

/// Reference panel reveal alpha base.
const PANEL_ALPHA_BASE: f32 = 0.15;

/// Reference opened scroll animation tick count.
const SCROLL_TICKS: f32 = 7.0;

/// Status list font size in logical pixels.
const STATUS_FONT_SIZE_PX: f32 = 20.0;

/// Status list line height derived from the default 1.2x font ratio.
pub(crate) const STATUS_LINE_HEIGHT_PX: f32 = STATUS_FONT_SIZE_PX * 1.2;

/// Maximum wrapped status lines retained by the reference slot window.
pub(crate) const STATUS_VISIBLE_LINES: usize = 3;

/// Decoded status-message icon textures keyed by lower-case sprite file name.
#[derive(Resource, Debug, Default)]
pub(crate) struct StatusScreenImages {
    /// Icon handles and source dimensions keyed by sprite file name.
    icons: HashMap<String, StatusIconTexture>,
}

impl StatusScreenImages {
    /// Resolves one normalized sprite file name to its texture metadata.
    pub(crate) fn get(&self, key: &str) -> Option<&StatusIconTexture> {
        self.icons.get(key)
    }
}

/// One decoded status-screen icon texture and its source pixel size.
#[derive(Debug, Clone)]
pub(crate) struct StatusIconTexture {
    /// Uploaded icon texture handle.
    pub(crate) handle: Handle<Image>,

    /// Source icon width in logical pixels.
    pub(crate) width: f32,

    /// Source icon height in logical pixels.
    pub(crate) height: f32,
}

/// One UI part owned by the status-message slot list.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) enum StatusScreenPart {
    /// Translucent opening/message panel for one slot.
    Panel {
        /// Active slot index.
        index: usize,
    },

    /// Optional status-screen icon for one slot.
    Icon {
        /// Active slot index.
        index: usize,
    },

    /// Clipped three-line typewriter text window for one slot.
    TextWindow {
        /// Active slot index.
        index: usize,
    },

    /// Typewriter text content for one slot.
    Text {
        /// Active slot index.
        index: usize,
    },
}

/// Pure opening/reveal animation values for one normal status message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NormalMessageAnimation {
    /// Opening vertical panel reveal fraction in zero..one.
    pub(crate) reveal_fraction: f32,

    /// Opening horizontal panel scroll fraction in zero..one.
    pub(crate) scroll_offset: f32,

    /// Combined panel alpha value.
    pub(crate) panel_alpha: f32,

    /// Number of characters revealed by the typewriter.
    pub(crate) revealed_chars: usize,

    /// Whether the action icon is visible after opening.
    pub(crate) icon_visible: bool,
}

impl NormalMessageAnimation {
    /// Computes reference opening, panel and typewriter state for elapsed ticks.
    pub(crate) fn new(elapsed_ticks: u64, char_count: usize) -> Self {
        let reveal_fraction = match elapsed_ticks {
            0 => 0.0,
            1 => 0.5,
            _ => 1.0,
        };
        let scroll_offset = (elapsed_ticks.saturating_sub(2) as f32 / SCROLL_TICKS).clamp(0.0, 1.0);
        let state = elapsed_ticks.min(OPENING_TICKS) as f32;
        let panel_alpha = ((OPENING_TICKS as f32 - state) / OPENING_TICKS as f32).clamp(0.0, 1.0)
            * PANEL_ALPHA_SCALE
            + PANEL_ALPHA_BASE;
        let reveal_start = OPENING_TICKS + 1;
        let revealed_chars = if elapsed_ticks < reveal_start {
            0
        } else {
            (((elapsed_ticks - reveal_start) / REVEAL_TICK_INTERVAL) + 1) as usize
        }
        .min(char_count);
        let icon_visible = elapsed_ticks >= reveal_start;

        Self {
            reveal_fraction,
            scroll_offset,
            panel_alpha,
            revealed_chars,
            icon_visible,
        }
    }
}

/// Normalizes one authored status sprite token to a status.res file name.
pub(crate) fn normalize_status_sprite(token: &str) -> Option<String> {
    let trimmed = token.trim();

    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.replace('\\', "/").to_ascii_lowercase();
    let basename = lower.rsplit('/').next().unwrap_or(lower.as_str());
    let basename = basename
        .rsplit_once(':')
        .map_or(basename, |(_, value)| value);

    if basename.ends_with(".spr") {
        Some(basename.to_owned())
    } else {
        Some(format!("{basename}.spr"))
    }
}

/// Spawns the hidden normal status-message list and icon resources.
pub(crate) fn spawn_status_screen(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
    font: FontSource,
) {
    let icons = build_icon_images(scene, images);

    commands.insert_resource(StatusScreenImages { icons });
    commands
        .spawn((full_screen_node(), UiTargetCamera(camera)))
        .with_children(|root| {
            spawn_panels(root);
            spawn_icons(root);
            spawn_texts(root, font);
        });
}

/// Uploads decoded status icon images and indexes them by lower-case name.
fn build_icon_images(
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
) -> HashMap<String, StatusIconTexture> {
    let mut icons = HashMap::new();
    let Some(sprites) = scene.hud_sprites() else {
        return icons;
    };

    for icon in &sprites.icons {
        let size = icon.image.texture_descriptor.size;

        icons.insert(
            icon.name.to_ascii_lowercase(),
            StatusIconTexture {
                handle: images.add(icon.image.clone()),
                width: size.width as f32,
                height: size.height as f32,
            },
        );
    }

    icons
}

/// Spawns the hidden status panel nodes.
fn spawn_panels(root: &mut bevy::prelude::ChildSpawnerCommands<'_>) {
    for index in 0..STATUS_SLOT_COUNT {
        root.spawn((
            Node { ..absolute_node() },
            BackgroundColor(Color::NONE),
            Visibility::Hidden,
            StatusScreenPart::Panel { index },
        ));
    }
}

/// Spawns the hidden status icon image nodes.
fn spawn_icons(root: &mut bevy::prelude::ChildSpawnerCommands<'_>) {
    for index in 0..STATUS_SLOT_COUNT {
        root.spawn((
            ImageNode::new(Handle::default()).with_mode(NodeImageMode::Stretch),
            Node { ..absolute_node() },
            Visibility::Hidden,
            StatusScreenPart::Icon { index },
        ));
    }
}

/// Spawns the hidden clipped status text windows and typewriter text nodes.
fn spawn_texts(root: &mut bevy::prelude::ChildSpawnerCommands<'_>, font: FontSource) {
    for index in 0..STATUS_SLOT_COUNT {
        root.spawn((
            Node {
                overflow: Overflow::clip(),
                ..absolute_node()
            },
            Visibility::Hidden,
            StatusScreenPart::TextWindow { index },
        ))
        .with_child((
            Text::default(),
            TextFont::from(font.clone()).with_font_size(FontSize::Px(STATUS_FONT_SIZE_PX)),
            TextColor(Color::linear_rgb(0.0, 120.0 / 128.0, 0.0)),
            TextLayout::justify(Justify::Left),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                ..absolute_node()
            },
            Visibility::Hidden,
            StatusScreenPart::Text { index },
        ));
    }
}
