//! Startup HUD style tests.

use crate::runtime::startup::hud_text_shadow;

#[test]
fn hud_text_shadow_stays_close_to_text() {
    let shadow = hud_text_shadow();

    assert_eq!(shadow.offset.x, 2.0);
    assert_eq!(shadow.offset.y, 2.0);
}
