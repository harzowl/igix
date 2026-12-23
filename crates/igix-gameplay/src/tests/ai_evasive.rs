//! Authored AI movement speed and evasive behavior tests.

use super::fixtures::agent_at;
use crate::player::{CollisionBox, CollisionWorld, WorldVector};
use crate::systems::{
    AiAgent, AiAgentState, AiCombatConfig, AiEvasiveAction, AiMovementConfig, AiPerception,
    GrenadeBoxDimensions, GrenadeContactPoint, GrenadePhysics, PerceptionCandidate,
    blast_damage_at,
};

/// Builds one test perception snapshot.
fn sample_perception() -> AiPerception {
    AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 50.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    }
}

/// Builds an engaged agent with one target position and config.
fn engaged_agent(id: i32, target_x: f64, config: AiCombatConfig) -> AiAgent {
    let mut agent = agent_at(id, 1, WorldVector::ZERO, 0.0, sample_perception());

    agent.state = AiAgentState::Engage;
    agent.target.target_position = Some(WorldVector::horizontal(target_x, 0.0));
    agent.combat.weapon_state.config = Some(config);

    agent
}

/// Builds a grenade-capable combat config with deterministic fuse and flight times.
fn grenade_config(fly_time_seconds: f32, explode_time_seconds: f32) -> AiCombatConfig {
    AiCombatConfig {
        ai_combat_grenade: crate::systems::ai_combat::config::AiCombatGrenade {
            grenade_throw_probability: 1.0,
            grenade_min_distance_metres: 5.0,
            grenade_max_distance_metres: 20.0,
            grenade_min_fly_time_seconds: fly_time_seconds,
            grenade_random_fly_time_seconds: 0.0,
            grenade_min_explode_time_seconds: explode_time_seconds,
            grenade_random_explode_time_seconds: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    }
}

/// Builds a flat ground plane used by grenade contact tests.
fn flat_ground_world() -> CollisionWorld {
    let ground = CollisionBox {
        min: WorldVector::new(-100.0, -1.0, -100.0),
        max: WorldVector::horizontal(100.0, 100.0),
    };

    CollisionWorld::from_boxes(&[ground])
}

/// Builds the loaded grenade rigid-body geometry used by contact tests.
fn loaded_grenade_physics() -> GrenadePhysics {
    let raw_speed = crate::systems::ai_grenade::ENGINE_RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND;
    let contact_points = vec![
        GrenadeContactPoint {
            local_position: WorldVector::new(-0.05, 0.0, 0.0),
            restitution: 0.3,
            friction: 1.0,
        },
        GrenadeContactPoint {
            local_position: WorldVector::new(0.05, 0.0, 0.0),
            restitution: 0.3,
            friction: 1.0,
        },
        GrenadeContactPoint {
            local_position: WorldVector::new(0.0, 0.0, -0.05),
            restitution: 0.3,
            friction: 1.0,
        },
        GrenadeContactPoint {
            local_position: WorldVector::new(0.0, 0.0, 0.05),
            restitution: 0.3,
            friction: 1.0,
        },
        GrenadeContactPoint {
            local_position: WorldVector::new(0.0, -0.08, 0.0),
            restitution: 0.3,
            friction: 1.0,
        },
        GrenadeContactPoint {
            local_position: WorldVector::new(0.0, 0.08, 0.0),
            restitution: 0.3,
            friction: 1.0,
        },
    ];

    GrenadePhysics {
        mass: 0.3,
        gravity: 9.8,
        radius: 0.075,
        rest_speed_threshold: 3.0 * raw_speed,
        rest_energy_threshold: 0.016 * raw_speed * raw_speed,
        dimensions: GrenadeBoxDimensions {
            x: 0.1,
            y: 0.15,
            z: 0.1,
        },
        contact_points,
    }
}

#[test]
fn ai_movement_uses_loaded_walk_and_run_speeds() {
    let mut agent = agent_at(1, 1, WorldVector::ZERO, 0.0, sample_perception());
    let world = crate::player::CollisionWorld::default();

    agent.combat.movement = AiMovementConfig {
        walk_speed: 2.0,
        run_speed: 5.0,
    };
    agent.set_destination(WorldVector::horizontal(20.0, 0.0));
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 2.0).abs() < 1.0e-6);

    agent.position = WorldVector::ZERO;
    agent.set_destination(WorldVector::horizontal(20.0, 0.0));
    agent.core.move_run = true;
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 5.0).abs() < 1.0e-6);
}

#[test]
fn ai_evasive_lie_down_and_side_roll_respect_distance() {
    let config = AiCombatConfig {
        ai_combat_combat: crate::systems::ai_combat::config::AiCombatCombat {
            combat_movement_delay_seconds: 0.5,
            combat_lie_down_min_distance_metres: 5.0,
            ..Default::default()
        },
        ai_combat_evasive: crate::systems::ai_combat::config::AiCombatEvasive {
            evasive_action_probability: 1.0,
            evasive_stand_roll_lie_down_probability: 1.0,
            evasive_kneel_roll_lie_down_probability: 0.0,
            evasive_stand_roll_side_probability: 0.0,
            evasive_kneel_roll_side_probability: 0.0,
        },
        ..AiCombatConfig::default()
    };
    let mut far = engaged_agent(2, 10.0, config);

    assert_eq!(far.advance_evasive(), Some(AiEvasiveAction::StandLieDown));
    assert!(far.combat.evasive_state.evasive_ticks_remaining > 0);
    assert_eq!(far.advance_evasive(), None);

    let mut close = engaged_agent(2, 2.0, config);

    assert_eq!(
        close.advance_evasive(),
        Some(AiEvasiveAction::StandSideRoll)
    );
    assert_ne!(close.combat.evasive_state.evasive_direction, 0);
}

#[test]
fn ai_evasive_disabled_probability_does_not_trigger() {
    let config = AiCombatConfig {
        ai_combat_evasive: crate::systems::ai_combat::config::AiCombatEvasive {
            evasive_action_probability: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(2, 10.0, config);

    assert_eq!(agent.advance_evasive(), None);
    assert_eq!(agent.combat.evasive_action, AiEvasiveAction::None);
}

#[test]
fn ai_recoil_recovery_uses_authored_threshold_probability() {
    let mut config = AiCombatConfig {
        ai_combat_core: crate::systems::ai_combat::config::AiCombatCore {
            recoil_threshold: 1.0,
            ..Default::default()
        },
        ai_combat_combat: crate::systems::ai_combat::config::AiCombatCombat {
            combat_movement_delay_seconds: 0.5,
            ..Default::default()
        },
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_max_rounds_per_sequence: 10,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(4, 10.0, config);

    agent.core.ready_to_fire = true;
    assert!(agent.advance_order(1.0 / 30.0, &crate::player::CollisionWorld::default()));
    assert_eq!(agent.combat.weapon_state.recoil_recoveries, 1);
    assert!(agent.combat.ai_combat_sequence.sequence_cooldown_ticks >= 15);

    config.ai_combat_core.recoil_threshold = 0.0;

    let mut quiet = engaged_agent(4, 10.0, config);

    quiet.core.ready_to_fire = true;
    assert!(quiet.advance_order(1.0 / 30.0, &crate::player::CollisionWorld::default()));
    assert_eq!(quiet.combat.weapon_state.recoil_recoveries, 0);
}

#[test]
fn ai_aim_precision_and_close_combat_scale_authored_fields() {
    let precise = AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_hit_probability_min_range: 1.0,
            firing_hit_probability_max_range: 1.0,
            firing_aim_precision: 1.0,
            ..Default::default()
        },
        ai_combat_close: crate::systems::ai_combat::config::AiCombatClose {
            close_combat_hit_probability: 0.5,
            close_combat_damage: 0.4,
        },
        ..AiCombatConfig::default()
    };
    let imprecise = AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_aim_precision: 0.0,
            ..precise.ai_combat_firing
        },
        ..precise
    };

    assert!((precise.hit_probability_at(0.0, 100.0) - 1.0).abs() < 1.0e-6);
    assert!((imprecise.hit_probability_at(0.0, 100.0) - 0.5).abs() < 1.0e-6);
    assert!((precise.close_combat_damage_at(0.5, 1.0, 0.2) - 0.4).abs() < 1.0e-6);
    assert_eq!(precise.close_combat_damage_at(2.0, 1.0, 0.2), 0.0);
    assert_eq!(precise.close_combat_damage_at(0.5, 1.0, 0.9), 0.0);
}

#[test]
fn ai_grenade_schedules_authored_fuse_and_emits_explosion() {
    let config = grenade_config(1.0, 0.5);
    let mut agent = engaged_agent(5, 10.0, config);
    let world = CollisionWorld::default();
    let physics = GrenadePhysics::default();

    assert_eq!(
        agent
            .advance_grenade(false, &world, &physics)
            .expect("advance grenade"),
        None
    );
    assert_eq!(agent.combat.weapon_state.grenades_thrown, 1);
    assert_eq!(agent.combat.grenade_state.grenade_fuse_ticks, 45);
    assert_eq!(agent.combat.grenade_state.grenade_flight_ticks, 30);
    assert!(agent.combat.grenade_state.grenade_target.is_some());
    assert_eq!(agent.grenade_position(), Some(WorldVector::ZERO));
    assert!(agent.combat.grenade_state.grenade_velocity.is_some());

    assert_eq!(
        agent
            .advance_grenade(false, &world, &physics)
            .expect("advance grenade"),
        None
    );

    let projectile = agent.grenade_position().expect("flight projectile");

    assert!(projectile.x > 0.0 && projectile.x < 10.0);
    assert!(projectile.y > 0.0);

    for _ in 0..43 {
        assert_eq!(
            agent
                .advance_grenade(false, &world, &physics)
                .expect("advance grenade"),
            None
        );
    }

    let explosion = agent
        .advance_grenade(false, &world, &physics)
        .expect("advance grenade")
        .expect("explosion");

    assert!(explosion.position.x > 10.0);
    assert!(explosion.position.y < 0.0);
    assert_eq!(agent.grenade_position(), None);
}

#[test]
fn ai_grenade_surface_contact_bounces_and_detonates_with_loaded_geometry() {
    let config = grenade_config(0.5, 2.0);
    let mut agent = engaged_agent(5, 10.0, config);
    agent.position = WorldVector::vertical(1.0);

    let world = flat_ground_world();
    let physics = loaded_grenade_physics();

    assert_eq!(
        agent
            .advance_grenade(false, &world, &physics)
            .expect("advance grenade"),
        None
    );

    let mut explosion = None;
    let mut max_bounces = 0;

    for _ in 0..120 {
        match agent.advance_grenade(false, &world, &physics) {
            Ok(None) => {
                max_bounces = max_bounces.max(agent.combat.grenade_state.grenade_bounces);
            }
            Ok(Some(detonation)) => {
                explosion = Some(detonation);

                break;
            }
            Err(error) => panic!("grenade contact must not fail closed: {error}"),
        }
    }

    let explosion = explosion.expect("fuse must detonate");
    assert!(explosion.position.x.is_finite());
    assert!(explosion.position.y.is_finite());
    assert!(explosion.position.z.is_finite());
    assert!(max_bounces > 0);
}

#[test]
fn step_grenade_projectile_contact_applies_recovered_response() {
    let physics = loaded_grenade_physics();
    let world = flat_ground_world();
    let mut position = WorldVector::new(0.0, 0.2, 0.0);
    let mut velocity = WorldVector::vertical(-5.0);

    for _ in 0..3 {
        crate::systems::step_grenade_projectile(
            &mut position,
            &mut velocity,
            1.0 / 30.0,
            &world,
            &physics,
        )
        .expect("loaded contact solver");
    }

    assert!(
        velocity.y > 0.0,
        "contact must bounce the downward velocity, got {velocity:?}"
    );
    assert!(
        position.y >= 0.0,
        "contact must keep the body above the floor"
    );
}

#[test]
fn step_grenade_projectile_contact_fails_closed_without_loaded_geometry() {
    let physics = GrenadePhysics::default();
    let world = flat_ground_world();
    let mut position = WorldVector::new(0.0, 0.5, 0.0);
    let mut velocity = WorldVector::vertical(-5.0);
    let mut failure = None;

    for _ in 0..60 {
        let before_position = position;
        let before_velocity = velocity;

        match crate::systems::step_grenade_projectile(
            &mut position,
            &mut velocity,
            1.0 / 30.0,
            &world,
            &physics,
        ) {
            Ok(()) => {}
            Err(error) => {
                failure = Some((error, before_position, before_velocity));

                break;
            }
        }
    }

    let (error, before_position, before_velocity) =
        failure.expect("contact without loaded rigid-body geometry must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::UnsupportedBehavior);
    assert_eq!(position, before_position);
    assert_eq!(velocity, before_velocity);
}

#[test]
fn ai_grenade_blast_damage_applies_authored_falloff() {
    assert_eq!(blast_damage_at(2.0, 5.0, 10.0, 0.5), 0.5);
    assert_eq!(blast_damage_at(5.0, 5.0, 10.0, 0.5), 0.5);
    assert_eq!(blast_damage_at(10.0, 5.0, 10.0, 0.5), 0.25);
    assert_eq!(blast_damage_at(20.0, 5.0, 10.0, 0.5), 0.0);
}

#[test]
fn ai_engaged_agent_turns_to_face_detected_target() {
    let mut agent = agent_at(
        1,
        1,
        WorldVector::ZERO,
        70.0,
        AiPerception {
            cone_half_angle_degrees: 45.0,
            sight_range: 50.0,
            hearing_range: 20.0,
            aim_tolerance_degrees: 15.0,
        },
    );
    let target = PerceptionCandidate {
        id: 2,
        team: 2,
        has_line_of_sight: true,
        position: WorldVector::horizontal(10.0, 0.0),
    };

    assert_eq!(agent.perceive(&[target], 1), Some(2));
    assert!((agent.core.yaw_degrees - 90.0).abs() < 1.0e-6);
    assert!(agent.core.ready_to_fire);
}
