//! Normal status-list animation and sprite token tests.

use crate::status_screen::{NormalMessageAnimation, normalize_status_sprite};
use crate::status_screen_update::panel_color;

#[test]
fn normal_message_animation_matches_reference_opening_and_typewriter() {
    let start = NormalMessageAnimation::new(0, 10);

    assert_eq!(start.reveal_fraction, 0.0);
    assert_eq!(start.scroll_offset, 0.0);
    assert!((start.panel_alpha - 0.75).abs() < 1.0e-5);
    assert_eq!(start.revealed_chars, 0);
    assert!(!start.icon_visible);

    let half_open = NormalMessageAnimation::new(1, 10);

    assert_eq!(half_open.reveal_fraction, 0.5);
    assert_eq!(half_open.scroll_offset, 0.0);
    assert_eq!(half_open.revealed_chars, 0);

    let opened = NormalMessageAnimation::new(2, 10);

    assert_eq!(opened.reveal_fraction, 1.0);
    assert_eq!(opened.scroll_offset, 0.0);
    assert_eq!(opened.revealed_chars, 0);

    let scrolling = NormalMessageAnimation::new(3, 10);

    assert!((scrolling.scroll_offset - 1.0 / 7.0).abs() < 1.0e-5);

    let scroll_complete = NormalMessageAnimation::new(9, 10);

    assert_eq!(scroll_complete.scroll_offset, 1.0);
    assert_eq!(scroll_complete.revealed_chars, 0);
    assert!(!scroll_complete.icon_visible);
    assert!((scroll_complete.panel_alpha - 0.15).abs() < 1.0e-5);

    let first_char = NormalMessageAnimation::new(10, 10);

    assert_eq!(first_char.revealed_chars, 1);
    assert!(first_char.icon_visible);

    let reveal_pause = NormalMessageAnimation::new(11, 10);

    assert_eq!(reveal_pause.revealed_chars, 1);

    let second_char = NormalMessageAnimation::new(12, 10);

    assert_eq!(second_char.revealed_chars, 2);

    let complete = NormalMessageAnimation::new(100, 10);

    assert_eq!(complete.revealed_chars, 10);
}

#[test]
fn status_sprite_tokens_normalize_to_status_resource_names() {
    assert_eq!(
        normalize_status_sprite("STATUSSCREEN:ammo.spr").as_deref(),
        Some("ammo.spr")
    );
    assert_eq!(
        normalize_status_sprite("  statusscreen\\a_c4  ").as_deref(),
        Some("a_c4.spr")
    );
    assert_eq!(normalize_status_sprite("anya").as_deref(), Some("anya.spr"));
    assert_eq!(normalize_status_sprite(" ").as_deref(), None);
    assert_eq!(normalize_status_sprite("").as_deref(), None);
}

#[test]
fn status_panel_composes_reference_black_backing_and_green_fill() {
    let color = panel_color(0.5).to_linear();
    let expected_alpha = 0.33 + 0.67 * 0.5;

    assert!((color.alpha - expected_alpha).abs() < 1.0e-5);
    assert_eq!(color.red, 0.0);
    assert_eq!(color.blue, 0.0);
    assert!((color.green * expected_alpha - 0.25).abs() < 1.0e-5);
}
