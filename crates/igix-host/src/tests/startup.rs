//! Startup HUD style tests.

use crate::runtime::startup::{
    HUD_ALEXANDRIA_FONT_ASSET, HUD_ARIMO_FONT_ASSET, HUD_KELLY_SLAB_FONT_ASSET, gamma_grading,
    hud_text_shadow,
};

#[test]
fn display_gamma_grades_only_non_neutral_values() {
    assert!(gamma_grading(0.0).is_none());
    assert!(gamma_grading(f32::NAN).is_none());
    assert!(gamma_grading(1.0).is_none());

    let grading = gamma_grading(1.5).expect("non-neutral gamma grading");

    assert_eq!(grading.shadows.gamma, 1.5);
    assert_eq!(grading.midtones.gamma, 1.5);
    assert_eq!(grading.highlights.gamma, 1.5);
}

#[test]
fn hud_text_shadow_stays_close_to_text() {
    let shadow = hud_text_shadow();

    assert_eq!(shadow.offset.x, 2.0);
    assert_eq!(shadow.offset.y, 2.0);
}

#[test]
fn hud_uses_embedded_alexandria_primary_font() {
    assert_eq!(
        HUD_ALEXANDRIA_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/alexandria.ttf"
    );

    let bytes = include_bytes!("../runtime/fonts/alexandria.ttf");

    assert!(bytes.len() > 1024);
    assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    assert!(include_str!("../runtime/fonts/Alexandria.txt").contains("Hank Gillette"));
}

#[test]
fn hud_uses_embedded_kelly_slab_primary_font() {
    assert_eq!(
        HUD_KELLY_SLAB_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/kelly_slab.ttf"
    );

    assert_embedded_ofl_font(
        include_bytes!("../runtime/fonts/kelly_slab.ttf"),
        include_str!("../runtime/fonts/KellySlab.txt"),
        "Denis Masharov",
    );
}

#[test]
fn hud_uses_embedded_arimo_secondary_font() {
    assert_eq!(
        HUD_ARIMO_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/arimo.ttf"
    );

    assert_embedded_ofl_font(
        include_bytes!("../runtime/fonts/arimo.ttf"),
        include_str!("../runtime/fonts/Arimo.txt"),
        "The Arimo Project Authors",
    );
}

fn assert_embedded_ofl_font(bytes: &[u8], license: &str, copyright: &str) {
    assert!(bytes.len() > 1024);
    assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    assert!(license.contains(copyright));
    assert!(license.contains("SIL OPEN FONT LICENSE Version 1.1"));
}
