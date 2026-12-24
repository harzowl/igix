//! Sprite descriptor timing and fade-mode tests.

use super::*;
use crate::systems::SpriteParticle;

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
    assert_eq!(size.base, 0.7);
    assert_eq!(size.delta, 2.5);
    assert!(size.current > size.base);
    assert_eq!(*age_ticks, 1);
    assert_eq!(*life_ticks, 6);
    assert!(rotation.is_finite());

    let scale = 63.0 / 128.0;

    assert!((colour.red - 1.5 * scale).abs() < 1.0e-6);
    assert!((colour.green - 1.25 * scale).abs() < 1.0e-6);
    assert!((colour.blue - 1.0 * scale).abs() < 1.0e-6);
    assert_eq!(*fade_mode, SmokeFadeMode::Darkening);
    assert!(*alpha > 0.0 && *alpha <= 1.0);
}

#[test]
fn m203_trail_particle_uses_recovered_delay_life_rotation_and_screen_size() {
    let mut effects = EffectRuntime::new();

    effects.spawn_m203_trail(WorldVector::new(1.0, 2.0, 3.0));

    let particle = effects.particles.first().expect("M203 trail particle");

    assert_eq!(particle.sprite, EffectSprite::SmokeSpriteOne);
    assert_eq!(particle.fade_mode, SmokeFadeMode::Additive);
    assert_eq!(particle.min_screen_half_pixels, Some(0.5));
    assert!(particle.timing_state.hold_ticks >= 7);
    assert!(particle.timing_state.life_ticks > particle.timing_state.hold_ticks);
    assert!(particle.timing_state.size == 0.0 && particle.timing_state.base_size == 0.0);
    assert!(particle.timing_state.rotation_speed.abs() < 2.0);
    assert!(particle.velocity.x.abs() > 0.0 && particle.velocity.y == 0.0);

    let initial_tick = effects.descriptors().first().cloned().expect("descriptor");

    for _ in 0..20 {
        effects.step();
    }

    assert!(effects.particles.is_empty());
    assert!(effects.descriptors().is_empty());

    let EffectDescriptor::Sprite {
        min_screen_half_pixels,
        ..
    } = initial_tick
    else {
        panic!("sprite descriptor expected");
    };

    assert_eq!(min_screen_half_pixels, Some(0.5));
}

#[test]
fn material_impact_flags_gate_dust_and_secondary_explosion() {
    let mut effects = EffectRuntime::new();
    let mut material = sample_material(4, "Wood", 1.0, 2.0, 0.5);

    material.game_material.primary_impact.flag_a = false;
    material.game_material.primary_impact.flag_b = false;

    let quiet = material.impact_effect(false, 0);
    let incoming = WorldVector::vertical(-1.0);

    assert!(!quiet.dust_enabled);
    assert!(!quiet.secondary_explosion_enabled);
    effects.spawn_material_impact(
        WorldVector::ZERO,
        WorldVector::vertical(1.0),
        incoming,
        &quiet,
    );
    assert!(effects.particles.is_empty());
    assert!(effects.explosions.is_empty());
    assert!(effects.fragments.is_empty());

    material.game_material.primary_impact.flag_a = true;
    material.game_material.primary_impact.flag_b = true;

    let active = material.impact_effect(false, 0);

    assert!(active.dust_enabled);
    assert!(active.secondary_explosion_enabled);
    spawn_material_impact_bursts(&mut effects, &active, incoming);
    assert_gated_impact_bursts(&effects);
}

/// Spawns one repeated material impact burst for gating coverage.
fn spawn_material_impact_bursts(
    effects: &mut EffectRuntime,
    effect: &crate::definitions::MaterialImpactEffect,
    incoming: WorldVector,
) {
    for _ in 0..16 {
        effects.spawn_material_impact(
            WorldVector::ZERO,
            WorldVector::vertical(1.0),
            incoming,
            effect,
        );
    }
}

/// Asserts the enabled impact burst fields and recovered gated effects.
fn assert_gated_impact_bursts(effects: &EffectRuntime) {
    assert_eq!(effects.explosions.len(), 16);
    assert!(
        effects
            .explosions
            .iter()
            .all(|burst| (2..=4).contains(&burst.fragments) && burst.fireballs == 0)
    );
    assert!(
        (32..=64).contains(&effects.fragments.len()),
        "{}",
        effects.fragments.len()
    );
    assert!(
        effects
            .fragments
            .iter()
            .all(impact_fragment_matches_recovered)
    );
    assert!(!effects.particles.is_empty());
    assert!(
        effects
            .particles
            .iter()
            .all(impact_dust_particle_matches_recovered)
    );
}

/// Checks one material impact fragment's recovered model and motion fields.
fn impact_fragment_matches_recovered(fragment: &ImpactFragment) -> bool {
    fragment.model_name == "1012_01_1"
        && (fragment.scale - 0.1).abs() < 1e-6
        && fragment.remaining_ticks == 45
        && fragment.velocity.y > 0.0
        && fragment.velocity.length() >= 2.4
        && fragment.velocity.length() <= 5.0
}

#[test]
fn impact_fragments_follow_recovered_ballistics_and_expire() {
    let mut effects = EffectRuntime::new();
    let mut material = sample_material(11, "Concrete", 5.0, 25.0, 0.0);

    material.game_material.primary_impact.flag_b = true;

    let impact = material.impact_effect(false, 0);

    effects.spawn_material_impact(
        WorldVector::new(1.0, 2.0, 3.0),
        WorldVector::vertical(1.0),
        WorldVector::vertical(-1.0),
        &impact,
    );

    let initial = effects.fragments.first().cloned().expect("impact fragment");
    let descriptors = effects.fragment_model_descriptors();

    assert_eq!(descriptors.len(), effects.fragments.len());
    assert_eq!(descriptors[0].model_name, "1012_01_1");
    assert!((descriptors[0].scale - 0.1).abs() < 1e-6);
    assert_eq!(initial.remaining_ticks, 45);
    assert!(initial.velocity.y > 0.0);

    effects.step();

    let moved = &effects.fragments[0];

    assert_eq!(moved.remaining_ticks, 44);
    assert!(moved.position.y > initial.position.y);
    assert!(moved.velocity.y < initial.velocity.y);
    assert_ne!(moved.orientation, initial.orientation);

    for _ in 0..44 {
        effects.step();
    }

    assert!(effects.fragments.is_empty());
    assert!(effects.fragment_model_descriptors().is_empty());
}

/// Checks one concrete impact dust particle's recovered timing and tint.
fn impact_dust_particle_matches_recovered(particle: &SpriteParticle) -> bool {
    let timing = &particle.timing_state;

    particle.sprite == EffectSprite::ConcreteDust
        && particle.fade_mode == SmokeFadeMode::Alpha
        && (particle.alpha_state.base_alpha - 1.0).abs() <= 0.25
        && timing.hold_ticks == 15
        && (23..=30).contains(&timing.fade_ticks)
        && timing.life_ticks == timing.hold_ticks.saturating_add(timing.fade_ticks)
        && (particle.colour.red - 127.0 / 128.0).abs() < 1.0e-6
        && particle.min_screen_half_pixels == Some(0.5)
}
