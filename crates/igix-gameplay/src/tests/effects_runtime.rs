//! Effect runtime, material response and hitscan integration tests.

use crate::definitions::{
    GameMaterialDefinition, MaterialDefinition, MaterialImpactBlock, QMaterialComponent,
    QMaterialValues, TaskTypeRef,
};
use crate::player::{CollisionTriangle, CollisionWorld, WorldVector};
use crate::systems::{
    EffectDescriptor, EffectRuntime, EffectSprite, ExplosionBurst, ExplosionConfig, HitOutcome,
    SmokeConfig, SmokeFadeMode,
};

use super::systems::sample_weapon;

fn hitscan_outcome(
    world: &CollisionWorld,
    weapon: &crate::definitions::WeaponDefinition,
    materials: &[MaterialDefinition],
) -> HitOutcome {
    HitOutcome::builder()
        .origin(WorldVector::new(0.0, 1.0, 0.0))
        .direction(WorldVector::new(0.0, 0.0, -1.0))
        .range(10.0)
        .weapon(weapon)
        .targets(&[])
        .world(world)
        .materials(materials)
        .build()
}

fn sample_smoke_config(count: usize) -> SmokeConfig {
    SmokeConfig {
        alpha: 0.25,
        gamma: -0.5,
        particle_count: count,
        radius: 2.0,
        max_random_angle: 0.785,
        min_velocity: 4.5,
        max_velocity: 6.0,
        colour: igix_mission::ColorRgb {
            red: 1.5,
            green: 1.25,
            blue: 1.0,
        },
        life_time: 0.1,
        fade_time: 0.1,
        fade_mode: SmokeFadeMode::Darkening,
        sprite: EffectSprite::Smoke1,
        particle_size: 0.7,
        particle_size_delta: 2.5,
        min_rotation_speed: 0.25,
        max_rotation_speed: 0.5,
        intensity: 0.4,
        initial_generate_factor: 30.0,
        move_particles: false,
    }
}

fn q_component(raw: i32) -> QMaterialComponent {
    QMaterialComponent {
        real: raw as f32,
        scaled: raw as f32 / 1_048_576.0,
        raw,
    }
}

fn sample_material(
    index: usize,
    name: &str,
    threshold: f32,
    response: f32,
    tuning: f32,
) -> MaterialDefinition {
    let impact = MaterialImpactBlock {
        flag_a: true,
        flag_b: false,
        primary_texture: "hole.tex".to_owned(),
        secondary_texture: "dent.tex".to_owned(),
        decal_scale: 0.05,
        effect_resource: "1012_01_1".to_owned(),
    };

    MaterialDefinition {
        index,
        q_material: QMaterialValues {
            primary: q_component(192),
            secondary: q_component(96),
            tertiary: q_component(32),
        },
        game_material: GameMaterialDefinition {
            name: name.to_owned(),
            response_primary: threshold,
            response_secondary: response,
            response_tertiary: 0.0,
            flag: false,
            tuning_value: tuning,
            footstep_sounds: vec!["step".to_owned()],
            landing_sound: "land".to_owned(),
            rain_sound: "rain".to_owned(),
            impact_sounds: vec!["impact".to_owned()],
            hit_sound_a: String::new(),
            hit_sound_b: String::new(),
            primary_task_type: TaskTypeRef::Code { value: 0 },
            primary_impact: impact.clone(),
            secondary_task_type: TaskTypeRef::Code { value: 0 },
            secondary_impact: impact,
        },
        source_script: "test/material.qvm".to_owned(),
    }
}

/// Spawns one wood material impact using the shared fixture settings.
fn spawn_wood_impact(effects: &mut EffectRuntime) {
    let material = sample_material(4, "Wood", 1.0, 2.0, 0.5);
    let impact = material.impact_effect(false, 0);

    effects.spawn_material_impact(
        WorldVector::new(2.0, 1.0, -3.0),
        WorldVector::vertical(1.0),
        &impact,
        false,
    );
}

#[test]
fn hitscan_uses_loaded_material_index_response_and_damage_scale() {
    let world = CollisionWorld::from_triangles(vec![CollisionTriangle {
        first: WorldVector::new(-5.0, -5.0, -2.0),
        second: WorldVector::new(5.0, -5.0, -2.0),
        third: WorldVector::new(0.0, 5.0, -2.0),
        material: 11,
    }]);
    let materials = vec![sample_material(11, "Concrete", 1.0, 2.0, 0.5)];
    let weapon = sample_weapon();
    let outcome = hitscan_outcome(&world, &weapon, &materials);

    assert!(outcome.world_hit);
    assert_eq!(outcome.material_index, Some(11));
    assert_eq!(outcome.material_name.as_deref(), Some("Concrete"));
    assert!(outcome.penetrated);
    assert!((outcome.damage_scale - 0.5).abs() < 1e-6);
    assert!((outcome.distance - 2.0).abs() < 1e-5);
    assert!(outcome.normal.z > 0.9);

    let missing = hitscan_outcome(
        &world,
        &weapon,
        &[sample_material(24, "Wrapped", 0.0, 0.0, 0.0)],
    );

    assert_eq!(missing.material_index, None);
    assert_eq!(missing.material_name, None);
    assert!(!missing.penetrated);
    assert_eq!(missing.damage_scale, 1.0);
}

#[test]
fn effects_spawn_step_describe_and_expire() {
    let mut effects = EffectRuntime::new();
    let smoke = sample_smoke_config(4);
    let explosion = ExplosionConfig {
        radius: 5.0,
        falloff_radius: 1.5,
        damage_scale: 2.0,
        sound_name: "explo_02_m".to_owned(),
        fragments: 3,
        fireballs: 2,
    };

    effects.emit_smoke(7, WorldVector::ZERO, WorldVector::ZERO, &smoke, 4, 1);
    effects.spawn_explosion(WorldVector::horizontal(1.0, 0.0), &explosion);
    assert_eq!(effects.particles.len(), 4);
    assert_eq!(effects.descriptors().len(), 5);
    assert!(effects.particles.iter().all(|particle| {
        particle.sprite == EffectSprite::Smoke1 && particle.fade_mode == SmokeFadeMode::Darkening
    }));

    let burst = ExplosionBurst {
        position: WorldVector::ZERO,
        radius: 5.0,
        falloff_radius: 1.5,
        damage_scale: 2.0,
        age_ticks: 0,
        age_fraction: 0.0,
        duration_ticks: 1,
        fragments_left: 3,
        fireballs: 2,
        fireballs_left: 2,
        sound_name: "explo_02_m".to_owned(),
    };

    assert_eq!(burst.radius, 5.0);

    for _ in 0..7 {
        effects.step();
    }

    assert!(effects.particles.is_empty());
}

/// Asserts tracer and impact descriptors carry authored colours and initial expansion.
fn assert_tracer_and_impact_descriptors(
    descriptors: &[EffectDescriptor],
    start: WorldVector,
    end: WorldVector,
) {
    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Tracer {
                start: a,
                end: b,
                start_colour,
                ..
            } if *a == start
                && *b == end
                && *start_colour
                    == igix_mission::ColorRgb {
                        red: 1.0,
                        green: 0.5,
                        blue: 0.0,
                    }
        )
    }));
    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Impact {
                lethal: true,
                expansion,
                ..
            } if *expansion == 0.0
        )
    }));
}

#[test]
fn effects_spawn_advance_and_describe_tracers_and_impacts() {
    let mut effects = EffectRuntime::new();
    let start = WorldVector::vertical(1.0);
    let end = WorldVector::new(0.0, 1.0, -5.0);

    effects.spawn_tracer(
        start,
        end,
        2,
        igix_mission::ColorRgb {
            red: 1.0,
            green: 0.5,
            blue: 0.0,
        },
        igix_mission::ColorRgb {
            red: 1.0,
            green: 1.0,
            blue: 0.0,
        },
    );
    effects.spawn_actor_impact(end, true, None);
    assert_eq!(effects.tracers.len(), 1);
    assert_eq!(effects.impacts.len(), 1);

    let descriptors = effects.descriptors();

    assert_tracer_and_impact_descriptors(&descriptors, start, end);

    effects.advance(1.0 / 30.0);

    let tracer = &effects.tracers[0];

    assert_eq!(tracer.age_ticks, 1);
    assert!(tracer.alpha < 1.0);
    effects.advance(1.0);
    assert!(effects.tracers.is_empty());
    assert!(effects.impacts.is_empty());
}

#[test]
fn effects_smoke_respects_capacity_and_movement() {
    let mut effects = EffectRuntime::new();
    let mut config = sample_smoke_config(2);

    config.move_particles = true;
    effects.emit_smoke(7, WorldVector::ZERO, WorldVector::ZERO, &config, 5, 1);
    assert_eq!(effects.particles.len(), 2);

    let before_x: Vec<f64> = effects
        .particles
        .iter()
        .map(|particle| particle.position.x)
        .collect();

    effects.emit_smoke(
        7,
        WorldVector::new(1.0, 0.0, 0.0),
        WorldVector::new(1.0, 0.0, 0.0),
        &config,
        1,
        2,
    );
    assert_eq!(effects.particles.len(), 2);

    for (particle, before) in effects.particles.iter().zip(before_x) {
        assert!((particle.position.x - before - 1.0).abs() < 1e-9);
    }

    spawn_wood_impact(&mut effects);

    assert_eq!(effects.impacts.len(), 1);
    assert_eq!(effects.decals.len(), 1);

    let impact = &effects.impacts[0];

    assert_eq!(impact.material_index, Some(4));
    assert_eq!(
        impact.colour,
        igix_mission::ColorRgb {
            red: 192.0 / 255.0,
            green: 96.0 / 255.0,
            blue: 32.0 / 255.0,
        }
    );
    assert_eq!(impact.sound_name.as_deref(), Some("impact"));
    assert_eq!(effects.decals[0].texture, "hole.tex");
    assert_eq!(effects.decals[0].scale, 0.05);
}

#[test]
fn effects_material_impact_publishes_decal_and_impact_descriptors() {
    let mut effects = EffectRuntime::new();

    spawn_wood_impact(&mut effects);

    let descriptors = effects.descriptors();

    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Decal { texture, scale, .. }
                if texture == "hole.tex" && (*scale - 0.05).abs() < 1e-6
        )
    }));
    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Impact {
                material_name: Some(name),
                decal_texture,
                ..
            } if name == "Wood" && decal_texture == "hole.tex"
        )
    }));
}

#[test]
fn effects_advance_uses_real_elapsed_time() {
    let mut effects = EffectRuntime::new();
    let mut config = sample_smoke_config(1);

    config.life_time = 0.25;
    config.fade_time = 0.25;
    effects.emit_smoke(1, WorldVector::ZERO, WorldVector::ZERO, &config, 1, 1);
    effects.advance(0.25);

    assert_eq!(effects.particles[0].age_ticks, 7);
    assert!(effects.particles[0].alpha >= 0.39);
    effects.advance(0.15);
    assert!(effects.particles[0].alpha < 0.25);
    effects.advance(0.2);
    assert!(effects.particles.is_empty());
}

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
        colour,
        fade_mode,
        alpha,
        ..
    }) = descriptors.first()
    else {
        panic!("sprite descriptor expected");
    };

    assert_eq!(*sprite, EffectSprite::Smoke1);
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
