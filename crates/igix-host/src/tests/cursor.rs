//! Retail software cursor offset and sprite helper tests.

use bevy::math::Vec2;

use crate::cursor::cursor_sprite_origin;

#[test]
fn cursor_sprite_applies_retail_pointer_offset() {
    let origin = cursor_sprite_origin(Some(Vec2::new(40.0, 25.0))).expect("cursor origin");

    assert!((origin.x - 38.0).abs() < 1.0e-4);
    assert!((origin.y - 25.0).abs() < 1.0e-4);
    assert!(cursor_sprite_origin(None).is_none());
}
