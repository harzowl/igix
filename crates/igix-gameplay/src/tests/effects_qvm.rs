//! Data-driven smoke, weather, mine-field and shared explosion flow tests.

use igix_task::Scalar;

use crate::flow::{ExplosionSpec, MissionEffectEvent};
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;
use crate::systems::{EffectSprite, SmokeFadeMode};
use crate::tests::gameplay_fields as fields;
use crate::tests::object_support::{runtime_from, try_runtime_from};

fn smoke_record() -> GameplayTaskRecord {
    fields::gameplay_record(
        1,
        "Smoke",
        vec![
            fields::gameplay_position("Position", 0.0, 0.0, 0.0),
            fields::gameplay_float("Alpha", 0.25),
            fields::gameplay_float("Gamma", -0.5),
            fields::gameplay_int("Number of Particles", 5),
            fields::gameplay_float("Radius", 2.0),
            fields::gameplay_float("Maximum Random Angle", 0.75),
            fields::gameplay_float("Minimum Velocity", 4.5),
            fields::gameplay_float("Maximum Velocity", 6.0),
            fields::gameplay_color("Colour", 2.0, 1.5, 1.0),
            fields::gameplay_float("Life Time", 1.5),
            fields::gameplay_float("Fade Time", 2.0),
            fields::gameplay_int("Fade Mode", 2),
            fields::gameplay_int("Sprite index", 2),
            fields::gameplay_float("Particle Size", 0.7),
            fields::gameplay_float("Particle Size Delta", 2.5),
            fields::gameplay_float("Minimum Rotation Speed", 0.25),
            fields::gameplay_float("Maximum Rotation Speed", 0.5),
            fields::gameplay_float("Intensity", 0.4),
            fields::gameplay_float("Initial generate factor value", 30.0),
            fields::gameplay_expression("Generate factor", "external.gen"),
            fields::gameplay_bool("Move Particles", true),
        ],
    )
}

fn rain_record() -> GameplayTaskRecord {
    fields::gameplay_record(
        2,
        "RainEffect",
        vec![
            fields::gameplay_bool("Is Rain", true),
            fields::gameplay_float("Traceline start", 50.0),
            fields::gameplay_float("Traceline end", 20.0),
            fields::gameplay_expression("Is Active", "external.rain"),
            fields::gameplay_float("Rain Alpha", 0.135),
        ],
    )
}

fn mine_record(interval: f32, delay: f32) -> GameplayTaskRecord {
    fields::gameplay_record(
        3,
        "MineField",
        vec![
            fields::gameplay_position("Position", 4096.0, 0.0, 0.0),
            fields::gameplay_expression("Explode", "external.boom"),
            fields::gameplay_float("Explosion radius (meter)", 3.0),
            fields::gameplay_float("Explosion falloff radius (meter)", 1.5),
            fields::gameplay_float("Explosion damage scale", 4.5),
            fields::gameplay_float("Explosion delay (seconds)", delay),
            fields::gameplay_int("Explosion fragments", 3),
            fields::gameplay_int("Explosion fireballs", 2),
            fields::gameplay_text("Explosion sound", "explo_02_m"),
            fields::gameplay_int("Explode close to task ID", -1),
            fields::gameplay_float(
                "Explosion delay between explosions (seconds) -1: explode once",
                interval,
            ),
            fields::gameplay_bool("Snap explosion to ground", true),
        ],
    )
}

fn explode_object_record() -> GameplayTaskRecord {
    let mut values = vec![fields::gameplay_expression(
        "Explosion expression",
        "external.boom",
    )];

    values.extend(fields::gameplay_explosion_fields(0.0));
    values.extend([
        fields::gameplay_text("Model", "tank"),
        fields::gameplay_text("Destroyed model", "wreck"),
    ]);

    fields::gameplay_record(30, "ExplodeObject", values)
}

/// Asserts the first smoke emission published all authored emitter fields.
fn assert_initial_smoke_config(config: &crate::systems::SmokeConfig) {
    assert_eq!(config.smoke_particle.particle_count, 5);
    assert_eq!(config.smoke_core.radius, 2.0);
    assert_eq!(config.sprite, EffectSprite::SmokeSpriteTwo);
    assert_eq!(config.fade_mode, SmokeFadeMode::Darkening);
    assert_eq!(
        config.colour,
        igix_mission::ColorRgb {
            red: 2.0,
            green: 1.5,
            blue: 1.0,
        }
    );
    assert_eq!(config.smoke_core.life_time, 1.5);
    assert_eq!(config.smoke_core.fade_time, 2.0);
    assert_eq!(config.smoke_particle.particle_size, 0.7);
    assert_eq!(config.smoke_particle.particle_size_delta, 2.5);
    assert_eq!(config.smoke_min.min_velocity, 4.5);
    assert_eq!(config.smoke_max.max_velocity, 6.0);
    assert_eq!(config.smoke_min.min_rotation_speed, 0.25);
    assert_eq!(config.smoke_max.max_rotation_speed, 0.5);
    assert_eq!(config.smoke_core.intensity, 0.4);
    assert!(config.smoke_core.move_particles);
}

#[test]
fn smoke_emitter_consumes_authored_fields_and_generate_expression() {
    let mut runtime = runtime_from(vec![smoke_record()]);

    runtime.set_symbol("external.gen", Scalar::Float { value: 90.0 });
    runtime.step().expect("smoke step");

    let events = runtime.drain_effect_events();

    assert_eq!(events.len(), 1);

    let MissionEffectEvent::SmokeEmission {
        task_id,
        particles,
        tick,
        config,
        ..
    } = &events[0]
    else {
        panic!("expected smoke emission");
    };

    assert_eq!(*task_id, 1);
    assert_eq!(*tick, 1);
    assert_eq!(*particles, 3);
    assert_initial_smoke_config(config);
    assert!(matches!(
        runtime.symbol("Smoke_1.vGenerateFactor"),
        Some(Scalar::Float { value }) if (value - 90.0).abs() < 1e-6
    ));

    runtime.set_symbol("external.gen", Scalar::Int { value: 30 });
    runtime.set_task_position(1, WorldVector::new(1.5, 0.0, 0.0));
    runtime.step().expect("moving smoke step");

    let events = runtime.drain_effect_events();
    let MissionEffectEvent::SmokeEmission {
        movement,
        particles,
        ..
    } = &events[0]
    else {
        panic!("expected moving smoke emission");
    };

    assert_eq!(*particles, 1);
    assert!((movement.x - 1.5).abs() < 1e-4);
}

#[test]
fn smoke_emission_rate_is_fixed_at_30_hz_across_render_frame_rates() {
    let mut runtime = runtime_from(vec![smoke_record()]);

    runtime.set_symbol("external.gen", Scalar::Float { value: 30.0 });

    let mut emitted = 0_u32;

    for _ in 0..60 {
        runtime.advance(1.0 / 60.0).expect("smoke frame");

        for event in runtime.drain_effect_events() {
            if let MissionEffectEvent::SmokeEmission { particles, .. } = event {
                emitted += particles;
            }
        }
    }

    assert_eq!(emitted, 30);
}

#[test]
fn rain_effect_consumes_authored_fields_and_fades_with_expression() {
    let mut runtime = runtime_from(vec![rain_record()]);

    runtime.set_symbol("external.rain", Scalar::Bool { value: true });
    runtime.advance(1.0).expect("rain active");

    let states = runtime.weather_states();

    assert_eq!(states.len(), 1);

    let state = &states[0];

    assert_eq!(state.task_id, 2);
    assert!(state.overlay.is_rain);
    assert_eq!(state.overlay.traceline_start, 50.0);
    assert_eq!(state.overlay.traceline_end, 20.0);
    assert_eq!(state.overlay.rain_alpha, 0.135);
    assert_eq!(state.overlay.fade, 0.5);
    assert!(state.overlay.active);
    assert!(matches!(
        runtime.symbol("RainEffect_2.vFade"),
        Some(Scalar::Float { value }) if (value - 0.5).abs() < 1e-6
    ));

    runtime.advance(1.0).expect("rain fully active");
    assert_eq!(runtime.weather_states()[0].overlay.fade, 1.0);

    runtime.set_symbol("external.rain", Scalar::Bool { value: false });
    runtime.advance(1.0).expect("rain fading out");
    assert_eq!(runtime.weather_states()[0].overlay.fade, 0.5);
    runtime.advance(1.0).expect("rain inactive");

    let state = &runtime.weather_states()[0];

    assert_eq!(state.overlay.fade, 0.0);
    assert!(!state.overlay.active);
    assert_eq!(
        runtime.symbol("RainEffect_2.isRun"),
        Some(Scalar::Bool { value: false })
    );
}

/// One collected mine-field explosion event with its scheduling fields.
struct MineExplosion {
    /// Explosion specification attached to the event.
    spec: crate::flow::types_effects::ExplosionSpec,

    /// Whether the explosion snaps to ground.
    snap_to_ground: bool,

    /// Optional close-object task id.
    close_to_task_id: Option<i32>,
}

/// Steps a mine-field runtime and collects emitted explosion events.
fn collect_mine_explosions(runtime: &mut crate::flow::MissionFlowRuntime) -> Vec<MineExplosion> {
    let mut explosions = Vec::new();

    for _ in 0..30 {
        runtime.step().expect("mine field step");
        collect_explosion_events(runtime, &mut explosions);
    }

    explosions
}

/// Drains current effect events into mine explosion records.
fn collect_explosion_events(
    runtime: &mut crate::flow::MissionFlowRuntime,
    explosions: &mut Vec<MineExplosion>,
) {
    for event in runtime.drain_effect_events() {
        let MissionEffectEvent::ObjectExplosion {
            snap_to_ground,
            explode_close_to_task_id,
            spec,
            ..
        } = event
        else {
            continue;
        };

        explosions.push(MineExplosion {
            spec,
            snap_to_ground,
            close_to_task_id: explode_close_to_task_id,
        });
    }
}

#[test]
fn mine_field_consumes_authored_schedule_and_snaps_flag() {
    let mut runtime = runtime_from(vec![mine_record(0.2, 0.1)]);

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });

    let explosions = collect_mine_explosions(&mut runtime);

    assert!(explosions.len() >= 2);

    let explosion = &explosions[0];

    assert_eq!(explosion.spec.tuning.damage_scale, 1.0);
    assert_eq!(explosion.spec.tuning.radius, 3.0);
    assert_eq!(explosion.spec.tuning.falloff_radius, 1.5);
    assert_eq!(explosion.spec.explosion_damage_scale, 4.5);
    assert_eq!(explosion.spec.tuning.fragments, 3);
    assert_eq!(explosion.spec.tuning.fireballs, 2);
    assert_eq!(explosion.spec.tuning.sound_name, "explo_02_m");
    assert!(explosion.snap_to_ground);
    assert_eq!(explosion.close_to_task_id, Some(-1));
}

#[test]
fn shared_explodable_fields_feed_explosion_spec_and_event() {
    let mut runtime = runtime_from(vec![explode_object_record()]);

    let spec = runtime.explosion_spec(30).expect("explosion spec loaded");
    let expected = ExplosionSpec {
        tuning: crate::flow::types_effects::ExplosionTuning {
            damage_scale: 1.0,
            radius: 2.0,
            falloff_radius: 1.5,
            fragments: 3,
            fireballs: 2,
            sound_name: "explo_02_m".to_owned(),
        },
        explosion_damage_scale: 1.0,
        delay_seconds: 0.0,
    };

    assert_eq!(spec, &expected);

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.step().expect("explode object step");

    let events = runtime.drain_effect_events();

    assert!(events.iter().any(|event| {
        matches!(
                    event,
                    MissionEffectEvent::ObjectExplosion {
        task_id, spec, ..
        }
                        if *task_id == 30 && *spec == expected
                )
    }));
}

#[test]
fn effect_tasks_fail_closed_when_required_fields_are_missing_or_invalid() {
    let mut missing_smoke = smoke_record();
    missing_smoke
        .fields
        .retain(|field| field.name != "Fade Time");

    let error = try_runtime_from(vec![missing_smoke]).expect_err("missing smoke field");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Fade Time"), "{}", error.reason());

    let mut invalid_smoke = smoke_record();

    for field in &mut invalid_smoke.fields {
        if field.name == "Fade Mode" {
            field.value = crate::mission::GameplayFieldValue::Int { value: 9 };
        }
    }

    let error = try_runtime_from(vec![invalid_smoke]).expect_err("invalid fade mode");
    assert!(error.reason().contains("Fade Mode"), "{}", error.reason());

    let mut missing_rain = rain_record();
    missing_rain
        .fields
        .retain(|field| field.name != "Rain Alpha");

    let error = try_runtime_from(vec![missing_rain]).expect_err("missing rain field");
    assert!(error.reason().contains("Rain Alpha"), "{}", error.reason());

    let mut missing_mine = mine_record(-1.0, 0.0);

    missing_mine.fields.retain(|field| field.name != "Explode");

    let error = try_runtime_from(vec![missing_mine]).expect_err("missing mine field");
    assert!(error.reason().contains("Explode"), "{}", error.reason());

    let mut missing_explodable = explode_object_record();
    missing_explodable
        .fields
        .retain(|field| field.name != "Explosion sound");

    let error = try_runtime_from(vec![missing_explodable]).expect_err("missing explosion field");
    assert!(
        error.reason().contains("Explosion sound"),
        "{}",
        error.reason()
    );
}

#[test]
fn shared_explodable_owner_damage_scale_is_required() {
    let mut missing_damage_scale = explode_object_record();
    missing_damage_scale
        .fields
        .retain(|field| field.name != "Damage scale");

    let error = try_runtime_from(vec![missing_damage_scale])
        .expect_err("missing shared owner damage scale must fail closed");
    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(
        error.reason().contains("Damage scale"),
        "{}",
        error.reason()
    );
}

/// Rewrites one synthetic projected record with a chosen raw index and id.
fn indexed_record(
    mut record: GameplayTaskRecord,
    raw_task_index: usize,
    task_id: i32,
) -> GameplayTaskRecord {
    record.header.raw_task_index = raw_task_index;
    record.header.task_id = task_id;

    record
}

/// Builds one runtime from a raw parent tree and matching projected tasks.
fn raw_tree_runtime(
    raw_parent: igix_qvm::RecordedCall,
    tasks: Vec<GameplayTaskRecord>,
) -> crate::flow::MissionFlowRuntime {
    use crate::tests::fixtures::{int, manifest_args, recorded, text};

    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        recorded("Task_New", &[int(-1), text("Marker"), text("")]),
        raw_parent,
    ];
    let data = igix_mission::MissionData::extract(&calls).expect("mission data");
    let projected = crate::mission::MissionGameplayData { tasks };

    crate::flow::MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("raw-tree runtime")
}

/// Builds the synthetic raw parent declaration used by owner attachment tests.
fn attached_parent_raw_call() -> igix_qvm::RecordedCall {
    use crate::tests::fixtures::{FixtureArg, float, int, recorded, text};

    recorded(
        "Task_New",
        &[
            int(1),
            text("Building"),
            text(""),
            float(0.0),
            float(0.0),
            float(0.0),
            float(0.0),
            float(0.0),
            float(0.0),
            text("model"),
            FixtureArg::Nested { calls: Vec::new() },
        ],
    )
}

/// Builds one projected parent task carrying a valid play-sound field.
fn attached_parent_record() -> GameplayTaskRecord {
    crate::mission::GameplayTaskRecord {
        header: igix_mission::TaskHeader {
            raw_task_index: 1,
            task_id: 1,
            script_name: String::new(),
        },
        type_name: "Train".to_owned(),
        script_name: String::new(),
        family: crate::mission::GameplayTaskFamily::Vehicle,
        fields: vec![fields::gameplay_expression("Play Sound", "TRUE")],
        trailing: Vec::new(),
    }
}

/// Builds a synthetic runtime with one effect task nested under one parent.
fn attached_effect_runtime(child: GameplayTaskRecord) -> crate::flow::MissionFlowRuntime {
    raw_tree_runtime(
        attached_parent_raw_call(),
        vec![indexed_record(child, 0, -1), attached_parent_record()],
    )
}

/// Builds one smoke record whose authored position is `x` metres along raw X.
fn smoke_at_metres_x(x: f32) -> GameplayTaskRecord {
    let mut smoke = smoke_record();
    let Some(field) = smoke
        .fields
        .iter_mut()
        .find(|field| field.name == "Position")
    else {
        return smoke;
    };

    field.value = crate::mission::GameplayFieldValue::Position {
        value: igix_mission::ObjectPosition {
            x: x * 4096.0,
            y: 0.0,
            z: 0.0,
        },
    };

    smoke
}

/// Seeds the test parent at its initial position with identity rotation.
fn seed_attached_parent(runtime: &mut crate::flow::MissionFlowRuntime) {
    runtime.seed_task_position_by_raw_index(1, WorldVector::new(10.0, 0.0, 0.0));
    runtime.seed_task_rotation_by_raw_index(
        1,
        crate::flow::TaskRotation::from_components(0.0, 0.0, 0.0, 1.0),
    );
}

/// Moves the test parent and rotates it a quarter turn around engine Y.
fn move_attached_parent(runtime: &mut crate::flow::MissionFlowRuntime) {
    let half_turn = std::f32::consts::FRAC_1_SQRT_2;

    runtime.set_task_pose_by_raw_index(
        1,
        WorldVector::new(15.0, 0.0, 0.0),
        crate::flow::TaskRotation::from_components(0.0, half_turn, 0.0, half_turn),
    );
}

/// Asserts one owner-transformed effect position matches the moved parent basis.
fn assert_owner_transformed_position(position: &WorldVector) {
    assert!((position.x - 15.0).abs() < 1e-4);
    assert!(position.y.abs() < 1e-4);
    assert!((position.z + 2.0).abs() < 1e-4);
}

#[test]
fn attached_smoke_follows_moving_rotated_owner() {
    let smoke = smoke_at_metres_x(12.0);
    let mut runtime = attached_effect_runtime(smoke);

    runtime.set_symbol("external.gen", Scalar::Int { value: 0 });
    seed_attached_parent(&mut runtime);
    runtime.step().expect("initial attached smoke step");
    assert!(runtime.drain_effect_events().is_empty());

    move_attached_parent(&mut runtime);
    runtime.step().expect("moving attached smoke step");

    let events = runtime.drain_effect_events();
    let MissionEffectEvent::SmokeEmission {
        raw_task_index,
        particles,
        position,
        movement,
        ..
    } = &events[0]
    else {
        panic!("expected attached smoke emission");
    };

    assert_eq!(*raw_task_index, 0);
    assert_eq!(*particles, 0);
    assert_owner_transformed_position(position);
    assert!((movement.x - 3.0).abs() < 1e-4);
    assert!(movement.y.abs() < 1e-4);
    assert!((movement.z + 2.0).abs() < 1e-4);
}

#[test]
fn attached_explode_object_reports_owner_transformed_position() {
    let mut explode = explode_object_record();

    explode.fields.push(fields::gameplay_position(
        "Position",
        12.0 * 4096.0,
        0.0,
        0.0,
    ));

    let mut runtime = attached_effect_runtime(explode);

    seed_attached_parent(&mut runtime);
    move_attached_parent(&mut runtime);
    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.step().expect("attached explode object step");

    let events = runtime.drain_effect_events();
    let MissionEffectEvent::ObjectExplosion { position, .. } = &events[0] else {
        panic!("expected attached object explosion");
    };

    assert_owner_transformed_position(position);
}

#[test]
fn smoke_emissions_keep_distinct_identities_for_negative_task_ids() {
    let first = indexed_record(smoke_record(), 0, -1);
    let second = indexed_record(smoke_record(), 1, -1);
    let mut runtime = runtime_from(vec![first, second]);

    runtime.set_symbol("external.gen", Scalar::Int { value: 90 });
    runtime.step().expect("smoke emitter step");

    let events = runtime.drain_effect_events();
    let ids: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            MissionEffectEvent::SmokeEmission { raw_task_index, .. } => Some(*raw_task_index),
            MissionEffectEvent::ObjectExplosion { .. } => None,
        })
        .collect();

    assert_eq!(ids, vec![0, 1]);
}

/// Builds the raw container call wrapping one smoke child placeholder.
fn gated_container_raw_call() -> igix_qvm::RecordedCall {
    use crate::tests::fixtures::{FixtureArg, int, recorded, text};

    recorded(
        "Task_New",
        &[
            int(2),
            text("ConditionalContainer"),
            text(""),
            text("external.smoke_gate"),
            text(""),
            text(""),
            FixtureArg::Nested { calls: Vec::new() },
        ],
    )
}

/// Builds one smoke task nested under an external-condition container.
fn container_gated_smoke_runtime() -> crate::flow::MissionFlowRuntime {
    let container = crate::mission::GameplayTaskRecord {
        header: igix_mission::TaskHeader {
            raw_task_index: 1,
            task_id: 2,
            script_name: String::new(),
        },
        type_name: "ConditionalContainer".to_owned(),
        script_name: String::new(),
        family: crate::mission::GameplayTaskFamily::MissionFlow,
        fields: vec![
            fields::gameplay_expression("Condition", "external.smoke_gate"),
            fields::gameplay_expression("Run at start", ""),
            fields::gameplay_expression("Run at stop", ""),
        ],
        trailing: Vec::new(),
    };

    raw_tree_runtime(
        gated_container_raw_call(),
        vec![indexed_record(smoke_record(), 0, -1), container],
    )
}

#[test]
fn disabled_container_stops_smoke_emission_until_reenabled() {
    let mut runtime = container_gated_smoke_runtime();

    runtime.set_symbol("external.gen", Scalar::Int { value: 90 });
    runtime.set_symbol("external.smoke_gate", Scalar::Bool { value: false });
    runtime.step().expect("initial gated smoke step");
    runtime.drain_effect_events();
    runtime.step().expect("hidden smoke step");
    assert!(runtime.drain_effect_events().is_empty());

    runtime.set_symbol("external.smoke_gate", Scalar::Bool { value: true });
    runtime.step().expect("container enable step");
    runtime.step().expect("visible smoke step");

    assert!(
        runtime
            .drain_effect_events()
            .iter()
            .any(|event| matches!(event, MissionEffectEvent::SmokeEmission { .. }))
    );
}
