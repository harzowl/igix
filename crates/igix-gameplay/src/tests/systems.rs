//! Animation, combat, AI, vehicle, effect and audio runtime tests.

use super::fixtures::agent_at;
use crate::definitions::{TaskTypeRef, WeaponAnimations, WeaponDefinition};
use crate::player::WorldVector;
use crate::systems::evaluate_curve;
use crate::systems::{
    ACTION_CHANNEL_COUNT, AiAgentState, AiCombatConfig, AiEvent, AiPerception, AnimationRuntime,
    AudioMixer, Combatant, Inventory, Mechanism, MechanismKind, MechanismState,
    PerceptionCandidate, StationaryGunMount, StreamRing, TrainConsist, TurretMount, VehicleBody,
    VehicleKind, VoiceRequest, WeaponRuntime, deterministic_unit, distance_attenuation,
    lateral_pan,
};

fn sample_perception() -> AiPerception {
    AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 50.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    }
}

fn sample_animations() -> WeaponAnimations {
    WeaponAnimations {
        core: crate::definitions::weapon_model::WeaponAnimationsCore {
            stand: 1,
            moving: 2,
            reload: 6,
        },
        fire: crate::definitions::weapon_model::WeaponAnimationsFire {
            fire_primary: 3,
            fire_secondary: 4,
            fire_tertiary: 5,
        },
        upper: crate::definitions::weapon_model::WeaponAnimationsUpper {
            upper_stand: 7,
            upper_walk: 8,
            upper_crouch: 9,
            upper_crouch_run: 10,
            upper_run: 11,
            upper_fire: 12,
            upper_reload: 13,
        },
    }
}

/// Builds the synthetic weapon identity fields used by weapon runtime tests.
fn sample_weapon_identity() -> crate::definitions::weapon_model::WeaponIdentity {
    crate::definitions::weapon_model::WeaponIdentity {
        weapon_id: 1,
        script_constant: "WEAPON_ID_TEST".to_owned(),
        name: "Test".to_owned(),
        manufacturer: "Test".to_owned(),
        description: "Test".to_owned(),
        weapon_type: 1,
        sight_display_type: crate::definitions::SightDisplayType::Crosshair,
        ammo_display_type: crate::definitions::AmmoDisplayType::Normal,
        mass_grams: 100,
        calibre_id: 1,
        damage_factor: 0.2,
        penetration_power: 1.0,
    }
}

/// Builds the synthetic weapon ballistics fields used by weapon runtime tests.
fn sample_weapon_ballistics() -> crate::definitions::weapon_model::WeaponBallistics {
    crate::definitions::weapon_model::WeaponBallistics {
        reload_time: 2.0,
        muzzle_velocity: 400.0,
        bullets_per_round: 1,
        rounds_per_minute: 600,
        rounds_per_clip: 10,
        max_rounds_per_burst: 10,
        min_random_spread: 1.0,
        max_random_spread: 1.0,
        fixed_view_change_x: 1.0,
        fixed_view_change_z: 0.0,
        random_view_change_x: 0.1,
        random_view_change_z: 0.0,
    }
}

/// Builds the synthetic weapon presentation fields used by weapon runtime tests.
fn sample_weapon_presentation() -> crate::definitions::weapon_model::WeaponPresentation {
    crate::definitions::weapon_model::WeaponPresentation {
        type_of_weapon: "GUN".to_owned(),
        effective_range: 100.0,
        weapon_users: "Player".to_owned(),
        weapon_length: 100,
        barrel_length: 50,
        gun_model: "gun".to_owned(),
        casing_model: "casing".to_owned(),
        fire_sound: "shot".to_owned(),
        fire_sound_loop_end: "end".to_owned(),
        selectable_when_empty: true,
        extras: Vec::new(),
        seed_script: "test".to_owned(),
    }
}

pub(super) fn sample_weapon() -> WeaponDefinition {
    WeaponDefinition {
        identity: sample_weapon_identity(),
        ballistics: sample_weapon_ballistics(),
        presentation: sample_weapon_presentation(),
        animations: sample_animations(),
        ai_detection_event_range: crate::DataValue::Int { value: 122_880 },
        projectile_task_type: TaskTypeRef::Named {
            name: "SHOT".to_owned(),
        },
        weapon_task_type: TaskTypeRef::Named {
            name: "GUN".to_owned(),
        },
        scripting: crate::definitions::weapon_model::WeaponScripting::default(),
    }
}

#[test]
fn animation_channels_blend_and_mechanisms_interpolate() {
    let mut animation = AnimationRuntime::new();

    assert_eq!(animation.channels.len(), ACTION_CHANNEL_COUNT);
    animation.play(3, 42, 320);

    let events = animation.step();
    assert!(events.is_empty());
    assert!(animation.channels[3].blend_weight > 0.0);

    let events = animation.step();
    assert_eq!(events, vec![42]);
    assert_eq!(animation.channels[3].clip_id, -1);

    let mut door = Mechanism::builder()
        .task_id(7)
        .kind(MechanismKind::Door)
        .step_delta(0.5)
        .build();

    door.trigger(true);
    assert_eq!(door.step(), 0.5);
    assert_eq!(door.state, MechanismState::Opening);
    assert_eq!(door.step(), 1.0);
    assert_eq!(door.state, MechanismState::Open);
    door.trigger(false);
    door.step();
    door.step();
    assert_eq!(door.state, MechanismState::Closed);
}

#[test]
fn weapons_inventory_and_damage_use_data_driven_values() {
    let weapon = sample_weapon();
    let mut runtime = WeaponRuntime {
        weapon_id: 1,
        clip: 10,
        burst: 10,
        cooldown_ticks: 0,
        shots_fired: 0,
        shot_interval_ticks: 3,
        reloading: false,
    };

    assert!(runtime.tick(true, false));
    assert!(!runtime.tick(true, false));
    assert_eq!(runtime.cooldown_ticks, 2);
    runtime.tick(false, false);
    runtime.tick(false, false);
    assert!(runtime.tick(true, false));
    assert_eq!(runtime.clip, 8);

    let mut inventory = Inventory::default();
    inventory.limits.insert(4, 50);
    inventory.add_ammo(4, 80);
    assert_eq!(inventory.ammo.get(&4), Some(&50));
    assert!(inventory.take_round(4));

    let mut target = Combatant {
        id: 9,
        team: 2,
        health: 0.3,
        max_health: 0.3,
        dead: false,
    };
    assert!(target.apply_damage(weapon.identity.damage_factor * 2.0));
    assert!(target.dead);
}

#[test]
fn weapon_runtime_keeps_negative_clip_unlimited() {
    let mut weapon = sample_weapon();

    weapon.ballistics.rounds_per_clip = -1;

    let mut runtime = WeaponRuntime::for_weapon(&weapon);

    assert_eq!(runtime.clip, -1);
    assert!(runtime.tick(true, false));
    assert_eq!(runtime.clip, -1);
    assert_eq!(runtime.shots_fired, 1);
}

#[test]
fn ai_perception_team_filter_patrol_and_events_transition() {
    let mut agent = agent_at(1, 1, WorldVector::ZERO, 0.0, sample_perception());
    let friendly = PerceptionCandidate {
        id: 2,
        team: 1,
        has_line_of_sight: true,
        position: WorldVector::horizontal(0.0, 5.0),
    };
    let enemy = PerceptionCandidate {
        id: 3,
        team: 2,
        has_line_of_sight: true,
        position: WorldVector::horizontal(0.0, 10.0),
    };

    assert_eq!(agent.perceive(&[friendly, enemy], 1), Some(3));
    assert_eq!(agent.state, AiAgentState::Engage);
    assert!(agent.tick(2));

    agent.apply_event(&AiEvent::Patrol {
        nodes: vec![4, 5, 6],
    });
    assert_eq!(agent.state, AiAgentState::Patrol);
    agent.tick(3);
    assert_eq!(agent.patrol.patrol_index, 1);

    agent.apply_event(&AiEvent::Dead);
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.perceive(&[], 4), None);
}

/// Asserts a detached stationary gun only fires after attachment and loaded-limit aiming.
fn assert_stationary_gun_mount_cycle() {
    let mut mount = StationaryGunMount::detached();
    let limits = crate::systems::StationaryGunLimits::from_authored(25.0, -15.0, 75.0)
        .expect("valid stationary gun limits");

    assert!(!mount.fire());
    mount.attach(44, 2, 0.0, limits);
    mount.aim(100.0, 100.0);
    assert_eq!(mount.yaw_degrees, 75.0);
    assert_eq!(mount.pitch_degrees, 25.0);
    mount.aim(-200.0, -100.0);
    assert_eq!(mount.yaw_degrees, 285.0);
    assert_eq!(mount.pitch_degrees, -15.0);
    assert!(mount.fire());
    assert_eq!(mount.ammo, 1);
    assert!(mount.fire());
    assert!(!mount.fire());
    mount.detach();
    assert!(!mount.mounted());
}

#[test]
fn vehicles_trains_turrets_and_gun_mount_step() {
    let mut car = VehicleBody::new(VehicleKind::Car, WorldVector::ZERO, 0.0).build();

    for _ in 0..30 {
        car.step(1.0, 0.0);
    }

    assert!(car.position.z > 1.0);

    let path = vec![WorldVector::ZERO, WorldVector::horizontal(100.0, 0.0)];
    let mut train = TrainConsist::builder()
        .path(&path)
        .track_position(20.0)
        .car_count(2)
        .spacing(5.0)
        .build();

    assert_eq!(train.car_positions[0], WorldVector::horizontal(20.0, 0.0));
    train.advance(&path, 10.0, 2);
    assert_eq!(train.car_positions[0], WorldVector::horizontal(30.0, 0.0));

    let mut turret = TurretMount {
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        yaw_limit_degrees: 10.0,
        max_up_degrees: 20.0,
        max_down_degrees: 10.0,
        ammo: 2,
    };

    turret.aim_at(WorldVector::ZERO, WorldVector::new(10.0, 10.0, 1.0));
    assert!(turret.yaw_degrees.abs() <= 10.0);
    assert!(turret.fire());
    assert!(turret.fire());
    assert!(!turret.fire());

    assert_stationary_gun_mount_cycle();
}

#[test]
fn audio_mixer_enforces_voice_pool_and_spatial_math() {
    let mut mixer = AudioMixer::new();

    for index in 0..32 {
        assert!(mixer.submit(VoiceRequest {
            sound_id: index,
            base_gain: 1.0,
            pitch: 5.0,
            sample_rate: 22_050,
            looping: index % 2 == 0,
            position: WorldVector::ZERO
        }));
    }

    assert!(!mixer.submit(VoiceRequest {
        sound_id: 99,
        base_gain: 1.0,
        pitch: 1.0,
        sample_rate: 22_050,
        looping: false,
        position: WorldVector::ZERO
    }));

    let mixed = mixer.mix(
        WorldVector::ZERO,
        WorldVector::horizontal(1.0, 0.0),
        1.0,
        20.0,
    );

    assert_eq!(mixed.len(), 32);
    assert_eq!(mixed[0].pitch, 2.0);
    assert_eq!(mixed[0].frequency, 44_100);
    assert!(mixed[0].gain <= 1.0);
    assert!(mixed[0].pan.abs() <= 1.0);
    assert_eq!(evaluate_curve(&[0.0, 0.5, 1.0], 0.5), 0.5);
    mixer.release(0);
    assert_eq!(mixer.voices.len(), 31);
}

#[test]
fn audio_envelope_uses_recovered_inverse_distance_and_pan_math() {
    assert!((distance_attenuation(1.0, 1.0, 21.0) - 1.0).abs() < 1.0e-6);
    assert!((distance_attenuation(11.0, 1.0, 21.0) - 0.5).abs() < 1.0e-6);
    assert!(distance_attenuation(21.0, 1.0, 21.0).abs() < 1.0e-6);
    assert!(distance_attenuation(22.0, 1.0, 21.0).abs() < 1.0e-6);
    assert!((distance_attenuation(0.0, 2.0, 2.0) - 1.0).abs() < 1.0e-6);
    assert!(distance_attenuation(3.0, 2.0, 2.0).abs() < 1.0e-6);

    let right = WorldVector::horizontal(1.0, 0.0);
    let pan = lateral_pan(WorldVector::horizontal(10.0, 0.0), right, 1.0, 20.0);

    assert!((pan - 10.0 / 21.0).abs() < 1.0e-6);
    assert!(lateral_pan(WorldVector::horizontal(50.0, 0.0), right, 1.0, 20.0).abs() <= 1.0);
    assert!(lateral_pan(WorldVector::ZERO, right, 0.0, 0.0).abs() < 1.0e-6);
}

#[test]
fn stream_ring_prefills_ninety_percent_and_rewinds_loop() {
    let mut ring = StreamRing::builder()
        .sample_rate(22_050)
        .channels(1)
        .looping(true)
        .build()
        .expect("stream ring");

    assert_eq!(ring.capacity_frames, 88_200);
    assert_eq!(ring.prefill_frames, 79_380);

    let payload = vec![0x44; 20_000];
    let prefilled = ring.prefill(&payload, 40_000).expect("prefill");

    assert_eq!(prefilled, 40_000);
    assert_eq!(ring.buffered_frames, 40_000);
    assert_eq!(
        ring.consume(30_000, &payload, 40_000).expect("consume"),
        30_000
    );
    assert_eq!(ring.buffered_frames, 40_000);
    assert_eq!(
        ring.consume(40_000, &payload, 40_000)
            .expect("consume loop"),
        40_000
    );
    assert_eq!(ring.buffered_frames, 40_000);
    ring.reset_loop();
    assert_eq!(ring.buffered_frames, 0);
    assert_eq!(ring.prefill(&payload, 100).expect("refill"), 100);
}

/// Builds an engaged firing agent with loaded clip capacity and combat config.
fn firing_agent(clip_capacity: i32, config: AiCombatConfig) -> crate::systems::AiAgent {
    let mut agent = agent_at(1, 1, WorldVector::ZERO, 0.0, sample_perception());

    agent.state = AiAgentState::Engage;
    agent.core.ready_to_fire = true;
    agent.combat.weapon_state.clip_capacity = clip_capacity;
    agent.combat.weapon_state.clip_remaining = clip_capacity;
    agent.combat.weapon_state.config = Some(config);

    agent
}

/// Builds a two-round burst config with three-tick shot spacing and long pauses.
fn burst_firing_config() -> AiCombatConfig {
    AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_max_rounds_per_sequence: 2,
            firing_minimum_delay_seconds: 1.0,
            firing_random_delay_seconds: 0.0,
            firing_minimum_shot_delay_seconds: 0.1,
            firing_random_shot_delay_seconds: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    }
}

#[test]
fn ai_firing_cadence_uses_authored_sequence_and_shot_delays() {
    let mut config = burst_firing_config();

    config.ai_combat_core.damage_scale = 0.5;
    config.ai_combat_firing.firing_hit_probability_min_range = 1.0;
    config.ai_combat_firing.firing_hit_probability_max_range = 0.3;

    let mut agent = firing_agent(0, config);
    let world = crate::player::CollisionWorld::default();
    let shot_delay_ticks = 3;
    let sequence_delay_ticks = 30;

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.ai_combat_sequence.sequence_rounds, 1);

    for _ in 0..shot_delay_ticks {
        assert!(!agent.advance_order(1.0 / 30.0, &world));
    }

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.ai_combat_sequence.sequence_rounds, 0);

    for _ in 0..sequence_delay_ticks + shot_delay_ticks {
        assert!(!agent.advance_order(1.0 / 30.0, &world));
    }

    assert!(agent.advance_order(1.0 / 30.0, &world));
}

#[test]
fn ai_firing_shows_muzzle_flash_for_two_combat_ticks() {
    let mut agent = firing_agent(0, burst_firing_config());
    let world = crate::player::CollisionWorld::default();
    let mut shots = Vec::new();
    let mut flashes = vec![agent.muzzle_flash_visible()];

    for _ in 0..3 {
        shots.push(agent.advance_order_with_fire_ticks(1.0 / 30.0, 1, &world));
        flashes.push(agent.muzzle_flash_visible());
    }

    assert_eq!(shots, vec![1, 0, 0]);
    assert_eq!(flashes, vec![false, true, true, false]);
}

#[test]
fn ai_fire_order_ticks_are_explicit_per_frame() {
    let mut agent = firing_agent(0, burst_firing_config());
    let world = crate::player::CollisionWorld::default();

    agent.combat.movement.walk_speed = 2.0;
    agent.set_destination(WorldVector::horizontal(20.0, 0.0));

    let steps = [
        (1.0 / 30.0, 1, 1, 2.0 / 30.0, 3),
        (1.0 / 60.0, 0, 0, 3.0 / 30.0, 3),
        (1.0 / 60.0, 2, 0, 4.0 / 30.0, 1),
        (1.0 / 60.0, 1, 0, 5.0 / 30.0, 0),
        (1.0 / 60.0, 1, 1, 6.0 / 30.0, 3),
    ];

    for (delta, ticks, fired, position, cooldown) in steps {
        assert_eq!(
            agent.advance_order_with_fire_ticks(delta, ticks, &world),
            fired
        );
        assert!((agent.position.x - position).abs() < 1.0e-6);
        assert_eq!(agent.combat.ai_combat_shot.shot_cooldown_ticks, cooldown);
    }

    assert_eq!(agent.combat.ai_combat_sequence.sequence_rounds, 0);
}

#[test]
fn ai_firing_sequence_uses_loaded_clip_percentages() {
    let config = AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_max_rounds_per_sequence: 10,
            firing_min_clip_percentage: 0.5,
            firing_random_clip_percentage: 0.0,
            firing_minimum_delay_seconds: 1.0,
            firing_minimum_shot_delay_seconds: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let mut agent = firing_agent(10, config);
    let world = crate::player::CollisionWorld::default();

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.ai_combat_sequence.sequence_round_limit, 5);
    assert_eq!(agent.combat.weapon_state.clip_remaining, 9);

    for _ in 0..4 {
        assert!(agent.advance_order(1.0 / 30.0, &world));
    }

    assert_eq!(agent.combat.weapon_state.clip_remaining, 5);
    assert_eq!(agent.combat.ai_combat_sequence.sequence_rounds, 0);
    assert!(agent.combat.ai_combat_sequence.sequence_cooldown_ticks > 0);
}

#[test]
fn ai_firing_sequence_random_clip_percentage_offsets_minimum() {
    let config = AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_max_rounds_per_sequence: 100,
            firing_min_clip_percentage: 0.1,
            firing_random_clip_percentage: 0.8,
            firing_minimum_shot_delay_seconds: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let mut agent = firing_agent(100, config);
    let world = crate::player::CollisionWorld::default();
    let roll = deterministic_unit(1, 0, 0x3D70);
    let expected = (100.0 * (roll * 0.8 + 0.1) + 0.5).floor() as i32;

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(
        agent.combat.ai_combat_sequence.sequence_round_limit,
        expected.max(1)
    );
}

#[test]
fn ai_agent_damage_accumulates_health_and_enters_dead_state() {
    let mut agent = agent_at(7, 2, WorldVector::ZERO, 0.0, sample_perception());

    assert_eq!(agent.core.health, 1.0);
    assert!(!agent.apply_damage(0.3));
    assert_eq!(agent.state, AiAgentState::Engage);
    assert!((agent.core.health - 0.7).abs() < 1.0e-6);
    assert!(agent.apply_damage(0.8));
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.core.health, 0.0);
    assert!(agent.apply_damage(0.5));
}

#[test]
fn ai_reload_timer_uses_authored_duration() {
    let config = AiCombatConfig {
        ai_combat_firing: crate::systems::ai_combat::config::AiCombatFiring {
            firing_max_rounds_per_sequence: 1,
            firing_minimum_delay_seconds: 0.0,
            firing_random_delay_seconds: 0.0,
            firing_minimum_shot_delay_seconds: 0.0,
            firing_random_shot_delay_seconds: 0.0,
            ..Default::default()
        },
        ..AiCombatConfig::default()
    };
    let world = crate::player::CollisionWorld::default();
    let mut agent = firing_agent(1, config);

    agent.combat.weapon_state.reload_duration_ticks = 5;

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.weapon_state.clip_remaining, 0);

    assert!(!agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.weapon_state.reload_ticks_remaining, 5);

    for _ in 0..5 {
        assert!(!agent.advance_order(1.0 / 30.0, &world));
    }

    assert_eq!(agent.combat.weapon_state.reload_ticks_remaining, 0);
    assert_eq!(agent.combat.weapon_state.clip_remaining, 1);
}
