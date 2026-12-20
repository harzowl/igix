//! Native OS cursor using the decoded retail pointer sprite image.

use bevy::asset::Assets;
use bevy::image::Image;
use bevy::prelude::{Commands, Entity, Handle};
use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage};
use igix_render::RenderSceneData;

/// Retail cursor task horizontal draw offset from the pointer position.
pub(crate) const CURSOR_HOTSPOT_OFFSET_X: f32 = -2.0;

/// Retail cursor task vertical draw offset from the pointer position.
pub(crate) const CURSOR_HOTSPOT_OFFSET_Y: f32 = 0.0;

/// Image-space hotspot matching the retail pointer draw offset.
#[must_use]
pub(crate) fn cursor_hotspot() -> (u16, u16) {
    (
        (-CURSOR_HOTSPOT_OFFSET_X).max(0.0) as u16,
        (-CURSOR_HOTSPOT_OFFSET_Y).max(0.0) as u16,
    )
}

/// Builds one native OS custom cursor icon from a decoded pointer image.
#[must_use]
pub(crate) fn custom_cursor_icon(handle: Handle<Image>) -> CursorIcon {
    CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
        handle,
        texture_atlas: None,
        flip_x: false,
        flip_y: false,
        rect: None,
        hotspot: cursor_hotspot(),
    }))
}

/// Installs the retail pointer image as the OS cursor when the scene has one.
pub(crate) fn install_system_cursor(
    commands: &mut Commands,
    window: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
) {
    let Some(image) = scene.cursor_image() else {
        return;
    };
    let handle = images.add(image.clone());

    commands.entity(window).insert(custom_cursor_icon(handle));
}
