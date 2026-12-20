//! Animation, combat, AI, vehicle, effect and audio runtime tests.

use crate::definitions::{TaskTypeRef, WeaponAnimations, WeaponDefinition};
use crate::player::WorldVector;
use crate::systems::evaluate_curve;
use crate::systems::{
    ACTION_CHANNEL_COUNT, AiAgent, AiAgentState, AiCombatConfig, AiEvent, AiPerception,
    AnimationRuntime, AudioMixer, Combatant, EffectDescriptor, EffectRuntime, ExplosionBurst,
    Inventory, Mechanism, MechanismKind, MechanismState, StationaryGunMount, StreamRing,
    TrainConsist, TurretMount, VehicleBody, VehicleKind, VoiceRequest, WeaponRuntime,
    apply_agent_damage, apply_damage,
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
        stand: 1,
        moving: 2,
        fire_primary: 3,
        fire_secondary: 4,
        fire_tertiary: 5,
        reload: 6,
        upper_stand: 7,
        upper_walk: 8,
        upper_crouch: 9,
        upper_crouch_run: 10,
        upper_run: 11,
        upper_fire: 12,
        upper_reload: 13,
    }
}

fn sample_weapon() -> WeaponDefinition {
    WeaponDefinition {
        weapon_id: 1,
        script_constant: "WEAPON_ID_TEST".to_owned(),
        name: "Test".to_owned(),
        manufacturer: "Test".to_owned(),
        description: "Test".to_owned(),
        weapon_type: 1,
        sight_display_type: 1,
        ammo_display_type: 1,
        mass_grams: 100,
        calibre_id: 1,
        damage_factor: 0.2,
        penetration_power: 1.0,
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
        type_of_weapon: "GUN".to_owned(),
        effective_range: 100.0,
        weapon_users: "Player".to_owned(),
        weapon_length: 100,
        barrel_length: 50,
        gun_model: "gun".to_owned(),
        casing_model: "casing".to_owned(),
        animations: sample_animations(),
        fire_sound: "shot".to_owned(),
        fire_sound_loop_end: "end".to_owned(),
        ai_detection_event_range: crate::DataValue::Int { value: 30 },
        projectile_task_type: TaskTypeRef::Named {
            name: "SHOT".to_owned(),
        },
        weapon_task_type: TaskTypeRef::Named {
            name: "GUN".to_owned(),
        },
        selectable_when_empty: true,
        extras: Vec::new(),
        seed_script: "test".to_owned(),
        config_script: None,
        raw_fields: Vec::new(),
        trailing: Vec::new(),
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

    let mut door = Mechanism::new(7, MechanismKind::Door, 0.5);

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

    assert!(crate::systems::tick_weapon(&mut runtime, true, false));
    assert!(!crate::systems::tick_weapon(&mut runtime, true, false));
    assert_eq!(runtime.cooldown_ticks, 2);
    crate::systems::tick_weapon(&mut runtime, false, false);
    crate::systems::tick_weapon(&mut runtime, false, false);
    assert!(crate::systems::tick_weapon(&mut runtime, true, false));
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
    assert!(apply_damage(&mut target, weapon.damage_factor * 2.0));
    assert!(target.dead);
}

#[test]
fn weapon_runtime_keeps_negative_clip_unlimited() {
    let mut weapon = sample_weapon();

    weapon.rounds_per_clip = -1;

    let mut runtime = crate::systems::weapon_runtime(&weapon);

    assert_eq!(runtime.clip, -1);
    assert!(crate::systems::tick_weapon(&mut runtime, true, false));
    assert_eq!(runtime.clip, -1);
    assert_eq!(runtime.shots_fired, 1);
}

#[test]
fn ai_perception_team_filter_patrol_and_events_transition() {
    let mut agent = AiAgent::new(
        1,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );
    let friendly = (2, 1, WorldVector::new(0.0, 0.0, 5.0), true);
    let enemy = (3, 2, WorldVector::new(0.0, 0.0, 10.0), true);

    assert_eq!(agent.perceive(&[friendly, enemy], 1), Some(3));
    assert_eq!(agent.state, AiAgentState::Engage);
    assert!(agent.tick(2));

    agent.apply_event(&AiEvent::Patrol {
        nodes: vec![4, 5, 6],
    });
    assert_eq!(agent.state, AiAgentState::Patrol);
    agent.tick(3);
    assert_eq!(agent.patrol_index, 1);

    agent.apply_event(&AiEvent::Dead);
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.perceive(&[], 4), None);
}

#[test]
fn vehicles_trains_turrets_and_gun_mount_step() {
    let mut car = VehicleBody::new(VehicleKind::Car, WorldVector::new(0.0, 0.0, 0.0), 0.0);

    for _ in 0..30 {
        car.step(1.0, 0.0);
    }

    assert!(car.position.z > 1.0);

    let path = vec![
        WorldVector::new(0.0, 0.0, 0.0),
        WorldVector::new(100.0, 0.0, 0.0),
    ];
    let mut train = TrainConsist::place(&path, 20.0, 2, 5.0);

    assert_eq!(train.car_positions[0], WorldVector::new(20.0, 0.0, 0.0));
    train.advance(&path, 10.0, 2);
    assert_eq!(train.car_positions[0], WorldVector::new(30.0, 0.0, 0.0));

    let mut turret = TurretMount {
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        yaw_limit_degrees: 10.0,
        max_up_degrees: 20.0,
        max_down_degrees: 10.0,
        ammo: 2,
    };

    turret.aim_at(
        WorldVector::new(0.0, 0.0, 0.0),
        WorldVector::new(10.0, 10.0, 1.0),
    );
    assert!(turret.yaw_degrees.abs() <= 10.0);
    assert!(turret.fire());
    assert!(turret.fire());
    assert!(!turret.fire());

    let mut mount = StationaryGunMount::detached();

    assert!(!mount.fire());
    mount.attach(44, 2, 0.0);
    mount.aim(0.0, 100.0);
    assert_eq!(mount.pitch_degrees, 75.0);
    assert!(mount.fire());
    assert!(mount.recoil > 0.0);
    mount.detach();
    assert!(!mount.mounted());
}

#[test]
fn effects_spawn_step_describe_and_expire() {
    let mut effects = EffectRuntime::new();

    effects.spawn_smoke(WorldVector::new(0.0, 0.0, 0.0), 4, 2);
    effects.spawn_explosion(WorldVector::new(1.0, 0.0, 0.0), 5.0, 4, 2);
    assert_eq!(effects.particles.len(), 4);
    assert_eq!(effects.descriptors().len(), 5);
    effects.step();
    effects.step();
    assert!(effects.particles.is_empty());
    effects.step();
    effects.step();
    assert!(effects.explosions.is_empty());

    let burst = ExplosionBurst {
        position: WorldVector::new(0.0, 0.0, 0.0),
        radius: 1.0,
        age_ticks: 0,
        age_fraction: 0.0,
        duration_ticks: 1,
        fragments_left: 0,
    };
    assert_eq!(burst.radius, 1.0);
}

#[test]
fn effects_spawn_advance_and_describe_tracers_and_impacts() {
    let mut effects = EffectRuntime::new();
    let start = WorldVector::new(0.0, 1.0, 0.0);
    let end = WorldVector::new(0.0, 1.0, -5.0);

    effects.spawn_tracer(start, end, 2);
    effects.spawn_impact(end, true);
    assert_eq!(effects.tracers.len(), 1);
    assert_eq!(effects.impacts.len(), 1);

    let descriptors = effects.descriptors();

    assert!(descriptors.iter().any(|descriptor| {
        matches!(
            descriptor,
            EffectDescriptor::Tracer { start: a, end: b, .. } if *a == start && *b == end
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

    effects.advance(1.0 / 30.0);

    let tracer = &effects.tracers[0];

    assert_eq!(tracer.age_ticks, 1);
    assert!(tracer.alpha < 1.0);
    effects.advance(1.0);
    assert!(effects.tracers.is_empty());
    assert!(effects.impacts.is_empty());
}

#[test]
fn audio_mixer_enforces_voice_pool_and_spatial_math() {
    let mut mixer = AudioMixer::new();

    for index in 0..32 {
        assert!(mixer.submit(VoiceRequest {
            sound_id: index,
            position: WorldVector::new(0.0, 0.0, 0.0),
            base_gain: 1.0,
            pitch: 5.0,
            sample_rate: 22_050,
            looping: index % 2 == 0,
        }));
    }

    assert!(!mixer.submit(VoiceRequest {
        sound_id: 99,
        position: WorldVector::new(0.0, 0.0, 0.0),
        base_gain: 1.0,
        pitch: 1.0,
        sample_rate: 22_050,
        looping: false,
    }));

    let mixed = mixer.mix(
        WorldVector::new(0.0, 0.0, 0.0),
        WorldVector::new(1.0, 0.0, 0.0),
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
fn stream_ring_prefills_ninety_percent_and_rewinds_loop() {
    let mut ring = StreamRing::new(22_050, 1, true).expect("stream ring");

    assert_eq!(ring.capacity_frames, 88_200);
    assert_eq!(ring.prefill_frames, 79_380);

    let payload = vec![0x44; 40_000];
    let prefilled = ring.prefill(&payload, 40_000).expect("prefill");

    assert_eq!(prefilled, 40_000);
    assert_eq!(ring.buffered_frames, 40_000);
    ring.consume(40_000, &payload, 40_000).expect("consume");
    assert!(ring.buffered_frames > 0);
    ring.reset_loop();
    assert_eq!(ring.buffered_frames, 0);
    assert_eq!(ring.prefill(&payload, 100).expect("refill"), 100);
}

#[test]
fn effects_advance_uses_real_elapsed_time() {
    let mut effects = EffectRuntime::new();

    effects.spawn_smoke(WorldVector::new(0.0, 0.0, 0.0), 1, 30);
    effects.advance(0.5);

    assert_eq!(effects.particles[0].age_ticks, 15);
    assert!(effects.particles[0].alpha < 1.0);
    effects.advance(0.6);
    assert!(effects.particles.is_empty());
}

#[test]
fn ai_firing_cadence_uses_authored_sequence_and_shot_delays() {
    let mut agent = AiAgent::new(
        1,
        1,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );

    agent.state = AiAgentState::Engage;
    agent.ready_to_fire = true;
    agent.combat.config = Some(AiCombatConfig {
        damage_scale: 0.5,
        firing_max_rounds_per_sequence: 2,
        firing_minimum_delay_seconds: 1.0,
        firing_random_delay_seconds: 0.0,
        firing_minimum_shot_delay_seconds: 0.1,
        firing_random_shot_delay_seconds: 0.0,
        firing_hit_probability_min_range: 1.0,
        firing_hit_probability_max_range: 0.3,
        ..AiCombatConfig::default()
    });

    let world = crate::player::CollisionWorld::default();
    let shot_delay_ticks = 3;
    let sequence_delay_ticks = 30;

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.sequence_rounds, 1);

    for _ in 0..shot_delay_ticks {
        assert!(!agent.advance_order(1.0 / 30.0, &world));
    }

    assert!(agent.advance_order(1.0 / 30.0, &world));
    assert_eq!(agent.combat.sequence_rounds, 0);

    for _ in 0..sequence_delay_ticks + shot_delay_ticks {
        assert!(!agent.advance_order(1.0 / 30.0, &world));
    }

    assert!(agent.advance_order(1.0 / 30.0, &world));
}

#[test]
fn ai_agent_damage_accumulates_health_and_enters_dead_state() {
    let mut agent = AiAgent::new(
        7,
        2,
        WorldVector::new(0.0, 0.0, 0.0),
        0.0,
        sample_perception(),
    );

    assert_eq!(agent.health, 1.0);
    assert!(!apply_agent_damage(&mut agent, 0.3));
    assert_eq!(agent.state, AiAgentState::Engage);
    assert!((agent.health - 0.7).abs() < 1.0e-6);
    assert!(apply_agent_damage(&mut agent, 0.8));
    assert_eq!(agent.state, AiAgentState::Dead);
    assert_eq!(agent.health, 0.0);
    assert!(apply_agent_damage(&mut agent, 0.5));
}
