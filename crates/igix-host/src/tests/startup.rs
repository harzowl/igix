//! Startup HUD style tests.

use crate::runtime::startup::{HUD_FONT_ASSET, hud_text_shadow};

#[test]
fn hud_text_shadow_stays_close_to_text() {
    let shadow = hud_text_shadow();

    assert_eq!(shadow.offset.x, 2.0);
    assert_eq!(shadow.offset.y, 2.0);
}

#[test]
fn hud_uses_embedded_alexandria_font() {
    assert_eq!(
        HUD_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/alexandria.ttf"
    );

    let bytes = include_bytes!("../runtime/fonts/alexandria.ttf");

    assert!(bytes.len() > 1024);
    assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    assert!(include_str!("../runtime/fonts/Alexandria.txt").contains("Hank Gillette"));
}
