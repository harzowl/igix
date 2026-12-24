//! Effect runtime, material response and hitscan integration tests.

use crate::definitions::{
    GameMaterialDefinition, MaterialDefinition, MaterialImpactBlock, QMaterialComponent,
    QMaterialValues, TaskTypeRef,
};
use crate::player::{CollisionTriangle, CollisionWorld, WorldVector};
use crate::systems::{
    ActorTarget, Combatant, EffectDescriptor, EffectRuntime, EffectSprite, ExplosionBurst,
    ExplosionConfig, HitOutcome, ImpactFragment, SmokeConfig, SmokeFadeMode,
};

use super::systems::sample_weapon;

mod extra;

/// Fires one synthetic hitscan ray through the shared builder config.
fn outcome_with_roll(
    origin: WorldVector,
    direction: WorldVector,
    weapon: &crate::definitions::WeaponDefinition,
    targets: &[ActorTarget],
    world: &CollisionWorld,
    materials: &[MaterialDefinition],
    penetration_roll: f64,
) -> HitOutcome {
    HitOutcome::builder()
        .origin(origin)
        .direction(direction)
        .range(10.0)
        .weapon(weapon)
        .targets(targets)
        .world(world)
        .materials(materials)
        .penetration_roll(penetration_roll)
        .build()
}

/// Fires one synthetic hitscan ray with the default penetration roll.
fn ray_outcome(
    origin: WorldVector,
    direction: WorldVector,
    weapon: &crate::definitions::WeaponDefinition,
    targets: &[ActorTarget],
    world: &CollisionWorld,
    materials: &[MaterialDefinition],
) -> HitOutcome {
    outcome_with_roll(origin, direction, weapon, targets, world, materials, 0.0)
}

/// Fires one negative-Z hitscan ray from the shared test origin.
fn forward_outcome(
    weapon: &crate::definitions::WeaponDefinition,
    targets: &[ActorTarget],
    world: &CollisionWorld,
    materials: &[MaterialDefinition],
    penetration_roll: f64,
) -> HitOutcome {
    outcome_with_roll(
        WorldVector::new(0.0, 1.0, 0.0),
        WorldVector::new(0.0, 0.0, -1.0),
        weapon,
        targets,
        world,
        materials,
        penetration_roll,
    )
}

fn hitscan_outcome(
    world: &CollisionWorld,
    weapon: &crate::definitions::WeaponDefinition,
    materials: &[MaterialDefinition],
) -> HitOutcome {
    ray_outcome(
        WorldVector::new(0.0, 1.0, 0.0),
        WorldVector::new(0.0, 0.0, -1.0),
        weapon,
        &[],
        world,
        materials,
    )
}

fn sample_smoke_config(count: usize) -> SmokeConfig {
    SmokeConfig {
        smoke_core: crate::systems::effects::config::SmokeCore {
            alpha: 0.25,
            gamma: -0.5,
            radius: 2.0,
            life_time: 0.1,
            fade_time: 0.1,
            intensity: 0.4,
            initial_generate_factor: 30.0,
            move_particles: false,
        },
        smoke_particle: crate::systems::effects::config::SmokeParticle {
            particle_count: count,
            particle_size: 0.7,
            particle_size_delta: 2.5,
        },
        smoke_max: crate::systems::effects::config::SmokeMax {
            max_random_angle: 0.785,
            max_velocity: 6.0,
            max_rotation_speed: 0.5,
        },
        smoke_min: crate::systems::effects::config::SmokeMin {
            min_velocity: 4.5,
            min_rotation_speed: 0.25,
        },
        colour: igix_mission::ColorRgb {
            red: 1.5,
            green: 1.25,
            blue: 1.0,
        },
        fade_mode: SmokeFadeMode::Darkening,
        sprite: EffectSprite::SmokeSpriteOne,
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
        source_script: "test/material.qvm".to_owned(),
        q_material: QMaterialValues {
            primary: q_component(192),
            secondary: q_component(96),
            tertiary: q_component(32),
        },
        game_material: GameMaterialDefinition {
            spec: crate::definitions::material::GameMaterialSpec {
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
            },
            primary_task_type: TaskTypeRef::Code { value: 0 },
            primary_impact: impact.clone(),
            secondary_task_type: TaskTypeRef::Code { value: 0 },
            secondary_impact: impact,
        },
    }
}

/// Spawns one wood material impact using the shared fixture settings.
fn spawn_wood_impact(effects: &mut EffectRuntime) {
    let material = sample_material(4, "Wood", 1.0, 2.0, 0.5);
    let impact = material.impact_effect(false, 0);

    effects.spawn_material_impact(
        WorldVector::new(2.0, 1.0, -3.0),
        WorldVector::vertical(1.0),
        WorldVector::vertical(-1.0),
        &impact,
    );
}

#[test]
fn hitscan_ray_damage_does_not_multiply_bullets_per_round() {
    let mut weapon = sample_weapon();

    weapon.ballistics.bullets_per_round = 3;

    let target = ActorTarget {
        combatant: Combatant {
            id: 7,
            team: 2,
            health: 1.0,
            max_health: 1.0,
            dead: false,
        },
        center: WorldVector::new(0.0, 1.0, -2.0),
        radius: 0.6,
    };
    let outcome = ray_outcome(
        WorldVector::new(0.0, 1.0, 0.0),
        WorldVector::new(0.0, 0.0, -1.0),
        &weapon,
        &[target],
        &CollisionWorld::default(),
        &[],
    );

    assert_eq!(outcome.target, Some(7));
    assert!((outcome.damage - weapon.identity.damage_factor).abs() < 1.0e-6);
}

#[test]
fn hitscan_uses_loaded_material_index_and_recovered_penetration_response() {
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
    assert!((outcome.distance - 10.0).abs() < 1e-5);
    assert_eq!(outcome.surfaces.len(), 1);

    let surface = &outcome.surfaces[0];

    assert_eq!(surface.material_index, Some(11));
    assert_eq!(surface.material_name.as_deref(), Some("Concrete"));
    assert!(surface.penetrated);
    assert!(surface.ricochet_chance < 0.0);
    assert!((surface.distance - 2.0).abs() < 1e-5);
    assert!(surface.normal.z > 0.9);

    let missing = hitscan_outcome(
        &world,
        &weapon,
        &[sample_material(24, "Wrapped", 0.0, 0.0, 0.0)],
    );

    assert_eq!(missing.surfaces.len(), 1);
    assert_eq!(missing.surfaces[0].material_index, None);
    assert_eq!(missing.surfaces[0].material_name, None);
    assert!(!missing.surfaces[0].penetrated);
    assert_eq!(missing.surfaces[0].ricochet_chance, 0.0);
    assert!((missing.distance - 2.0).abs() < 1e-5);
}

/// Builds one broad world-plane triangle at the supplied Z depth and material.
fn material_plane(z: f64, material: i16) -> CollisionTriangle {
    CollisionTriangle {
        first: WorldVector::new(-5.0, -5.0, z),
        second: WorldVector::new(5.0, -5.0, z),
        third: WorldVector::new(0.0, 5.0, z),
        material,
    }
}

/// Builds one actor target sphere centred on the negative Z ray at `2.0` height.
fn target_on_ray(id: i32, z: f64) -> ActorTarget {
    ActorTarget {
        combatant: Combatant {
            id,
            team: 2,
            health: 1.0,
            max_health: 1.0,
            dead: false,
        },
        center: WorldVector::new(0.0, 1.0, z),
        radius: 0.5,
    }
}

#[test]
fn hitscan_penetrates_glass_fence_and_wood_before_hitting_actor() {
    let world = CollisionWorld::from_triangles(vec![
        material_plane(-2.0, 14),
        material_plane(-3.0, 18),
        material_plane(-4.0, 3),
    ]);
    let materials = vec![
        sample_material(3, "Wood", 1.0, 10.0, 0.0),
        sample_material(14, "Glass", 0.0, 15.0, 0.0),
        sample_material(18, "Fence", 0.0, 30.0, 0.0),
    ];
    let weapon = sample_weapon();
    let outcome = forward_outcome(&weapon, &[target_on_ray(7, -6.0)], &world, &materials, 0.1);

    assert_eq!(outcome.target, Some(7));
    assert_eq!(outcome.surfaces.len(), 3);
    assert_eq!(
        outcome
            .surfaces
            .iter()
            .map(|surface| surface.material_name.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("Glass"), Some("Fence"), Some("Wood")]
    );
    assert!(outcome.surfaces.iter().all(|surface| surface.penetrated));
    assert!((outcome.surfaces[0].distance - 2.0).abs() < 1e-5);
    assert!((outcome.surfaces[1].distance - 3.0).abs() < 1e-5);
    assert!((outcome.surfaces[2].distance - 4.0).abs() < 1e-5);
    assert!((outcome.distance - 6.0).abs() < 1e-5);
    assert!((outcome.point.z + 6.0).abs() < 1e-5);
    assert!((outcome.damage - weapon.identity.damage_factor).abs() < 1e-6);
}

#[test]
fn hitscan_stops_at_impenetrable_material_before_actor() {
    let world = CollisionWorld::from_triangles(vec![material_plane(-2.0, 11)]);
    let materials = vec![sample_material(11, "Concrete", 5.0, 25.0, 0.0)];
    let weapon = sample_weapon();
    let outcome = forward_outcome(&weapon, &[target_on_ray(7, -6.0)], &world, &materials, 0.0);

    assert_eq!(outcome.target, None);
    assert_eq!(outcome.surfaces.len(), 1);
    assert!(!outcome.surfaces[0].penetrated);
    assert!((outcome.distance - 2.0).abs() < 1e-5);
    assert!((outcome.point.z + 2.0).abs() < 1e-5);
}

#[test]
fn hitscan_equal_threshold_penetration_uses_recovered_roll() {
    let world = CollisionWorld::from_triangles(vec![material_plane(-2.0, 3)]);
    let materials = vec![sample_material(3, "Wood", 1.0, 10.0, 0.0)];
    let weapon = sample_weapon();
    let targets = [target_on_ray(7, -6.0)];
    let passed = forward_outcome(&weapon, &targets, &world, &materials, 0.59);

    assert!(passed.surfaces[0].penetrated);
    assert_eq!(passed.target, Some(7));

    let stopped = forward_outcome(&weapon, &targets, &world, &materials, 0.6);

    assert!(!stopped.surfaces[0].penetrated);
    assert_eq!(stopped.target, None);
}

#[test]
fn effects_spawn_step_describe_and_expire() {
    let mut effects = EffectRuntime::new();
    let smoke = sample_smoke_config(4);
    let explosion = ExplosionConfig {
        tuning: crate::flow::types_effects::ExplosionTuning {
            radius: 5.0,
            falloff_radius: 1.5,
            damage_scale: 2.0,
            sound_name: "explo_02_m".to_owned(),
            fragments: 3,
            fireballs: 2,
        },
    };

    effects.emit_smoke(7, WorldVector::ZERO, WorldVector::ZERO, &smoke, 4, 1);
    effects.spawn_explosion(WorldVector::horizontal(1.0, 0.0), &explosion);
    assert_eq!(effects.particles.len(), 4);
    assert_eq!(effects.descriptors().len(), 5);
    assert!(effects.particles.iter().all(|particle| {
        particle.sprite == EffectSprite::SmokeSpriteOne
            && particle.fade_mode == SmokeFadeMode::Darkening
    }));

    let burst = ExplosionBurst {
        position: WorldVector::ZERO,
        radius: 5.0,
        falloff_radius: 1.5,
        damage_scale: 2.0,
        horizontal_scale: 5.0,
        vertical_scale: 5.0,
        timing: crate::systems::ExplosionBurstTiming {
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: 1,
        },
        fragments: 3,
        fireballs: 2,
        sound_name: "explo_02_m".to_owned(),
    };

    assert_eq!(burst.radius, 5.0);

    for _ in 0..7 {
        effects.step();
    }

    assert!(effects.particles.is_empty());
}

/// Asserts one tracer descriptor carries authored endpoint colours and alpha.
fn assert_tracer_descriptor(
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
                start_fraction,
                end_fraction,
                alpha,
                ..
            } if *a == start
                && *b == end
                && *alpha == 1.0
                && *start_fraction == 0.0
                && *end_fraction == 0.75
                && *start_colour
                    == igix_mission::ColorRgb {
                        red: 1.0,
                        green: 0.5,
                        blue: 0.0,
                    }
        )
    }));
}

#[test]
fn effects_spawn_advance_and_describe_tracers() {
    let mut effects = EffectRuntime::new();
    let start = WorldVector::vertical(1.0);
    let end = WorldVector::new(0.0, 1.0, -5.0);

    effects.spawn_tracer(
        start,
        end,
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
        0.0,
        0.75,
    );
    assert_eq!(effects.tracers.len(), 1);
    assert_eq!(effects.tracers[0].life_ticks, 1);

    let descriptors = effects.descriptors();

    assert_tracer_descriptor(&descriptors, start, end);

    effects.advance(1.0 / 30.0);

    assert_eq!(effects.tracers.len(), 1);
    assert_eq!(effects.tracers[0].age_ticks, 1);
    assert_eq!(effects.tracers[0].alpha, 1.0);
    effects.advance(1.0 / 30.0);
    assert!(effects.tracers.is_empty());
    assert!(effects.descriptors().is_empty());
}

#[test]
fn effects_smoke_respects_capacity_and_movement() {
    let mut effects = EffectRuntime::new();
    let mut config = sample_smoke_config(2);

    config.smoke_core.move_particles = true;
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

    assert_eq!(effects.decals.len(), 1);
    assert_eq!(effects.decals[0].texture, "dent.tex");
    assert_eq!(effects.decals[0].scale, 0.05);
}

#[test]
fn effects_material_impact_publishes_authored_decal_descriptor() {
    let mut effects = EffectRuntime::new();

    spawn_wood_impact(&mut effects);

    let descriptors = effects.descriptors();

    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Decal {
                texture,
                scale,
                alpha,
                ..
            } if texture == "dent.tex"
                && (*scale - 0.05).abs() < 1e-6
                && *alpha == 1.0
        )
    }));
}

#[test]
fn bullet_hole_decals_persist_without_a_timed_expiry() {
    let mut effects = EffectRuntime::new();

    spawn_wood_impact(&mut effects);
    effects.advance(120.0);

    assert_eq!(effects.decals.len(), 1);
    assert!(effects.descriptors().iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Decal { alpha, .. } if *alpha == 1.0
        )
    }));
}

#[test]
fn explosion_uses_recovered_fireball_lifetime() {
    let mut effects = EffectRuntime::new();
    let explosion = ExplosionConfig {
        tuning: crate::flow::types_effects::ExplosionTuning {
            radius: 1.0,
            falloff_radius: 0.0,
            damage_scale: 1.0,
            sound_name: String::new(),
            fragments: 2,
            fireballs: 1,
        },
    };

    effects.spawn_explosion(WorldVector::ZERO, &explosion);
    assert_eq!(effects.explosions[0].timing.duration_ticks, 75);
    effects.advance(2.0);
    assert_eq!(effects.explosions.len(), 1);
    effects.advance(1.0);
    assert!(effects.explosions.is_empty());
}

#[test]
fn effects_advance_uses_real_elapsed_time() {
    let mut effects = EffectRuntime::new();
    let mut config = sample_smoke_config(1);

    config.smoke_core.life_time = 0.25;
    config.smoke_core.fade_time = 0.25;
    effects.emit_smoke(1, WorldVector::ZERO, WorldVector::ZERO, &config, 1, 1);
    effects.advance(0.25);

    assert_eq!(effects.particles[0].timing_state.age_ticks, 7);
    assert!(effects.particles[0].alpha_state.alpha >= 0.39);
    effects.advance(0.15);
    assert!(effects.particles[0].alpha_state.alpha < 0.25);
    effects.advance(0.2);
    assert!(effects.particles.is_empty());
}

/// Computes the recovered raw smoke heading conjugated into render Y-up axes.
fn smoke_axis(alpha: f64, gamma: f64) -> WorldVector {
    let (sa, ca) = alpha.sin_cos();
    let (sg, cg) = gamma.sin_cos();

    WorldVector::new(sg * sa, ca, cg * sa).normalized()
}

/// Configures one smoke sample around a fixed recovered heading.
fn oriented_smoke_config(alpha: f64, gamma: f64, count: usize) -> SmokeConfig {
    let mut config = sample_smoke_config(count);

    config.smoke_core.alpha = alpha as f32;
    config.smoke_core.gamma = gamma as f32;
    config.smoke_core.radius = 0.0;
    config.smoke_min.min_velocity = 4.5;
    config.smoke_max.max_velocity = 6.0;

    config
}

#[test]
fn smoke_cone_follows_authored_alpha_and_gamma_heading() {
    let alpha = 1.780_236_f64;
    let gamma = -0.418_879_f64;
    let axis = smoke_axis(alpha, gamma);
    let mut config = oriented_smoke_config(alpha, gamma, 4);
    let mut effects = EffectRuntime::new();

    config.smoke_max.max_random_angle = 0.0;
    effects.emit_smoke(7, WorldVector::ZERO, WorldVector::ZERO, &config, 4, 1);

    assert_eq!(effects.particles.len(), 4);

    for particle in &effects.particles {
        let direction = particle.velocity.normalized();

        assert!((direction.x - axis.x).abs() < 1e-6);
        assert!((direction.y - axis.y).abs() < 1e-6);
        assert!((direction.z - axis.z).abs() < 1e-6);
    }
}

#[test]
fn smoke_cone_limits_spread_to_half_the_authored_maximum_angle() {
    let alpha = 1.780_236_f64;
    let gamma = -0.418_879_f64;
    let axis = smoke_axis(alpha, gamma);
    let max_angle = 0.785_398_f32;
    let cos_half_angle = f64::from(max_angle * 0.5).cos();
    let mut config = oriented_smoke_config(alpha, gamma, 256);
    let mut effects = EffectRuntime::new();

    config.smoke_max.max_random_angle = max_angle;
    effects.emit_smoke(7, WorldVector::ZERO, WorldVector::ZERO, &config, 256, 2);

    assert_eq!(effects.particles.len(), 256);

    for particle in &effects.particles {
        let direction = particle.velocity.normalized();
        let dot = direction.x * axis.x + direction.y * axis.y + direction.z * axis.z;

        assert!(dot >= cos_half_angle - 1e-6, "cone angle exceeded: {dot}");
    }
}
