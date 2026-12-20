//! Authored AI movement speed and evasive behavior tests.

use crate::player::{CollisionBox, CollisionWorld, WorldVector};
use crate::systems::{
    AiAgent, AiAgentState, AiCombatConfig, AiEvasiveAction, AiMovementConfig, AiPerception,
    GrenadePhysics, advance_evasive, advance_grenade, blast_damage_at, grenade_position,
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
    let mut agent = AiAgent::new(
        id,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );

    agent.state = AiAgentState::Engage;
    agent.target_position = Some(WorldVector::new(target_x, 0.0, 0.0));
    agent.combat.config = Some(config);

    agent
}

#[test]
fn ai_movement_uses_loaded_walk_and_run_speeds() {
    let mut agent = AiAgent::new(
        1,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );
    let world = crate::player::CollisionWorld::default();

    agent.combat.movement = AiMovementConfig {
        walk_speed: 2.0,
        run_speed: 5.0,
    };
    agent.set_destination(WorldVector::new(20.0, 0.0, 0.0));
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 2.0).abs() < 1.0e-6);

    agent.position = WorldVector::new(0.0, 0.0, 0.0);
    agent.set_destination(WorldVector::new(20.0, 0.0, 0.0));
    agent.move_run = true;
    agent.advance_order(1.0, &world);
    assert!((agent.position.x - 5.0).abs() < 1.0e-6);
}

#[test]
fn ai_evasive_lie_down_and_side_roll_respect_distance() {
    let config = AiCombatConfig {
        combat_movement_delay_seconds: 0.5,
        combat_lie_down_min_distance_metres: 5.0,
        evasive_action_probability: 1.0,
        evasive_stand_roll_lie_down_probability: 1.0,
        evasive_kneel_roll_lie_down_probability: 0.0,
        evasive_stand_roll_side_probability: 0.0,
        evasive_kneel_roll_side_probability: 0.0,
        ..AiCombatConfig::default()
    };
    let mut far = engaged_agent(2, 10.0, config);

    assert_eq!(
        advance_evasive(&mut far),
        Some(AiEvasiveAction::StandLieDown)
    );
    assert!(far.combat.evasive_ticks_remaining > 0);
    assert_eq!(advance_evasive(&mut far), None);

    let mut close = engaged_agent(2, 2.0, config);

    assert_eq!(
        advance_evasive(&mut close),
        Some(AiEvasiveAction::StandSideRoll)
    );
    assert_ne!(close.combat.evasive_direction, 0);
}

#[test]
fn ai_evasive_disabled_probability_does_not_trigger() {
    let config = AiCombatConfig {
        evasive_action_probability: 0.0,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(2, 10.0, config);

    assert_eq!(advance_evasive(&mut agent), None);
    assert_eq!(agent.combat.evasive_action, AiEvasiveAction::None);
}

#[test]
fn ai_recoil_recovery_uses_authored_threshold_probability() {
    let mut config = AiCombatConfig {
        recoil_threshold: 1.0,
        combat_movement_delay_seconds: 0.5,
        firing_max_rounds_per_sequence: 10,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(4, 10.0, config);

    agent.ready_to_fire = true;
    assert!(agent.advance_order(1.0 / 30.0, &crate::player::CollisionWorld::default()));
    assert_eq!(agent.combat.recoil_recoveries, 1);
    assert!(agent.combat.sequence_cooldown_ticks >= 15);

    config.recoil_threshold = 0.0;

    let mut quiet = engaged_agent(4, 10.0, config);

    quiet.ready_to_fire = true;
    assert!(quiet.advance_order(1.0 / 30.0, &crate::player::CollisionWorld::default()));
    assert_eq!(quiet.combat.recoil_recoveries, 0);
}

#[test]
fn ai_aim_precision_and_close_combat_scale_authored_fields() {
    let precise = AiCombatConfig {
        firing_hit_probability_min_range: 1.0,
        firing_hit_probability_max_range: 1.0,
        firing_aim_precision: 1.0,
        close_combat_hit_probability: 0.5,
        close_combat_damage: 0.4,
        ..AiCombatConfig::default()
    };
    let imprecise = AiCombatConfig {
        firing_aim_precision: 0.0,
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
    let config = AiCombatConfig {
        grenade_throw_probability: 1.0,
        grenade_min_distance_metres: 5.0,
        grenade_max_distance_metres: 20.0,
        grenade_min_fly_time_seconds: 1.0,
        grenade_random_fly_time_seconds: 0.0,
        grenade_min_explode_time_seconds: 0.5,
        grenade_random_explode_time_seconds: 0.0,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(5, 10.0, config);
    let world = CollisionWorld::default();
    let physics = GrenadePhysics::default();

    assert_eq!(advance_grenade(&mut agent, false, &world, &physics), None);
    assert_eq!(agent.combat.grenades_thrown, 1);
    assert_eq!(agent.combat.grenade_fuse_ticks, 45);
    assert_eq!(agent.combat.grenade_flight_ticks, 30);
    assert!(agent.combat.grenade_target.is_some());
    assert_eq!(
        grenade_position(&agent),
        Some(WorldVector::new(0.0, 0.0, 0.0))
    );
    assert!(agent.combat.grenade_velocity.is_some());

    assert_eq!(advance_grenade(&mut agent, false, &world, &physics), None);

    let projectile = grenade_position(&agent).expect("flight projectile");

    assert!(projectile.x > 0.0 && projectile.x < 10.0);
    assert!(projectile.y > 0.0);

    for _ in 0..43 {
        assert_eq!(advance_grenade(&mut agent, false, &world, &physics), None);
    }

    let explosion = advance_grenade(&mut agent, false, &world, &physics).expect("explosion");

    assert!(explosion.position.x > 10.0);
    assert!(explosion.position.y < 0.0);
    assert_eq!(grenade_position(&agent), None);
}

#[test]
fn ai_grenade_ballistic_flight_bounces_off_ground() {
    let config = AiCombatConfig {
        grenade_throw_probability: 1.0,
        grenade_min_distance_metres: 5.0,
        grenade_max_distance_metres: 20.0,
        grenade_min_fly_time_seconds: 0.5,
        grenade_random_fly_time_seconds: 0.0,
        grenade_min_explode_time_seconds: 2.0,
        grenade_random_explode_time_seconds: 0.0,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(5, 10.0, config);
    let ground = CollisionBox {
        min: WorldVector::new(-100.0, -1.0, -100.0),
        max: WorldVector::new(100.0, 0.0, 100.0),
    };
    let world = CollisionWorld::from_boxes(&[ground]);
    let physics = GrenadePhysics::default();

    assert_eq!(advance_grenade(&mut agent, false, &world, &physics), None);

    let mut bounced = false;

    for _ in 0..40 {
        let _ = advance_grenade(&mut agent, false, &world, &physics);

        if agent.combat.grenade_bounces > 0 {
            bounced = true;

            break;
        }
    }

    assert!(bounced, "grenade should bounce off the ground");

    let position = grenade_position(&agent).expect("bounced position");
    let velocity = agent.combat.grenade_velocity.expect("bounced velocity");

    assert!(
        position.y >= 0.0,
        "pos={position:?} vel={velocity:?} bounces={}",
        agent.combat.grenade_bounces
    );
    assert!(velocity.y > 0.0, "pos={position:?} vel={velocity:?}");
}

#[test]
fn ai_grenade_ballistic_flight_bounces_off_wall() {
    let config = AiCombatConfig {
        grenade_throw_probability: 1.0,
        grenade_min_distance_metres: 5.0,
        grenade_max_distance_metres: 20.0,
        grenade_min_fly_time_seconds: 1.0,
        grenade_random_fly_time_seconds: 0.0,
        grenade_min_explode_time_seconds: 2.0,
        grenade_random_explode_time_seconds: 0.0,
        ..AiCombatConfig::default()
    };
    let mut agent = engaged_agent(5, 10.0, config);
    let wall = CollisionBox {
        min: WorldVector::new(2.0, 0.0, -5.0),
        max: WorldVector::new(3.0, 10.0, 5.0),
    };
    let world = CollisionWorld::from_boxes(&[wall]);
    let physics = GrenadePhysics::default();

    assert_eq!(advance_grenade(&mut agent, false, &world, &physics), None);

    for _ in 0..40 {
        let _ = advance_grenade(&mut agent, false, &world, &physics);

        if agent.combat.grenade_bounces > 0 {
            break;
        }
    }

    assert!(
        agent.combat.grenade_bounces > 0,
        "grenade should hit the wall"
    );
    assert!(grenade_position(&agent).expect("wall bounce position").x <= 3.0);
    assert!(
        agent
            .combat
            .grenade_velocity
            .expect("wall bounce velocity")
            .x
            < 0.0
    );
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
    let mut agent = AiAgent::new(
        1,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        70.0,
        AiPerception {
            cone_half_angle_degrees: 45.0,
            sight_range: 50.0,
            hearing_range: 20.0,
            aim_tolerance_degrees: 15.0,
        },
    );
    let target = (2, 2, WorldVector::new(10.0, 0.0, 0.0), true);

    assert_eq!(agent.perceive(&[target], 1), Some(2));
    assert!((agent.yaw_degrees - 90.0).abs() < 1.0e-6);
    assert!(agent.ready_to_fire);
}
