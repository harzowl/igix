//! Sprite descriptor timing and fade-mode tests.

use super::*;

#[test]
fn descriptor_exposes_frame_growth_timing_colour_and_fade_mode() {
    let mut effects = EffectRuntime::new();
    let config = sample_smoke_config(1);

    effects.emit_smoke(5, WorldVector::ZERO, WorldVector::ZERO, &config, 1, 2);
    effects.step();

    let descriptors = effects.descriptors();
    let Some(EffectDescriptor::Sprite {
        sprite,
        frame,
        size,
        base_size,
        size_delta,
        age_ticks,
        life_ticks,
        rotation,
        alpha,
        colour,
        fade_mode,
        ..
    }) = descriptors.first()
    else {
        panic!("sprite descriptor expected");
    };

    assert_eq!(*sprite, EffectSprite::SmokeSpriteOne);
    assert_eq!(*frame, 0);
    assert_eq!(*base_size, 0.7);
    assert_eq!(*size_delta, 2.5);
    assert!(*size > *base_size);
    assert_eq!(*age_ticks, 1);
    assert_eq!(*life_ticks, 6);
    assert!(rotation.is_finite());
    assert_eq!(colour.red, 1.5);
    assert_eq!(colour.green, 1.25);
    assert_eq!(colour.blue, 1.0);
    assert_eq!(*fade_mode, SmokeFadeMode::Darkening);
    assert!(*alpha > 0.0 && *alpha <= 1.0);
}
