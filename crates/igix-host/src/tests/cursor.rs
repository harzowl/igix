//! Native OS cursor hotspot and icon helper tests.

use bevy::prelude::Handle;
use bevy::window::{CursorIcon, CustomCursor};

use crate::cursor::CursorHotspot;

#[test]
fn cursor_sprite_applies_retail_pointer_offset() {
    let hotspot = CursorHotspot::retail();

    assert_eq!(hotspot.x, 2);
    assert_eq!(hotspot.y, 0);
}

#[test]
fn custom_system_cursor_uses_retail_pointer_hotspot() {
    let icon = crate::cursor::custom_cursor_icon(Handle::default());

    let CursorIcon::Custom(CustomCursor::Image(image)) = icon else {
        panic!("expected custom image cursor");
    };

    assert_eq!(image.hotspot, (2, 0));
    assert!(image.texture_atlas.is_none());
    assert!(!image.flip_x);
    assert!(!image.flip_y);
    assert!(image.rect.is_none());
}
