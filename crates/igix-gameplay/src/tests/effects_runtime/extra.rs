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

#[test]
fn material_impact_flags_gate_dust_and_secondary_explosion() {
    let mut effects = EffectRuntime::new();
    let mut material = sample_material(4, "Wood", 1.0, 2.0, 0.5);

    material.game_material.primary_impact.flag_a = false;
    material.game_material.primary_impact.flag_b = false;

    let quiet = material.impact_effect(false, 0);

    assert!(!quiet.dust_enabled);
    assert!(!quiet.secondary_explosion_enabled);
    effects.spawn_material_impact(WorldVector::ZERO, WorldVector::vertical(1.0), &quiet, false);
    assert!(effects.particles.is_empty());
    assert!(effects.explosions.is_empty());

    material.game_material.primary_impact.flag_a = true;
    material.game_material.primary_impact.flag_b = true;

    let active = material.impact_effect(false, 0);

    assert!(active.dust_enabled);
    assert!(active.secondary_explosion_enabled);

    for _ in 0..16 {
        effects.spawn_material_impact(
            WorldVector::ZERO,
            WorldVector::vertical(1.0),
            &active,
            false,
        );
    }

    assert_eq!(effects.explosions.len(), 16);
    assert!(
        effects
            .explosions
            .iter()
            .all(|burst| (2..=4).contains(&burst.fragments_left) && burst.fireballs_left == 0)
    );
    assert!(!effects.particles.is_empty());
    assert!(effects.particles.iter().all(|particle| {
        particle.sprite == EffectSprite::ConcreteDust
            && particle.fade_mode == SmokeFadeMode::Alpha
            && (particle.alpha_state.base_alpha - 1.0).abs() <= 0.25
    }));
}
