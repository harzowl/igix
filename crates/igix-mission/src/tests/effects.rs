//! Effect task schema and extraction tests for smoke, weather and mine fields.

use igix_qvm::RecordedCall;

use super::{float, ident, int, string, task_call};
use crate::{
    MineFieldRecord, MissionErrorKind, RainEffectRecord, SmokeRecord, TaskType, task_fields,
};

/// Builds one complete synthetic `Smoke` task call.
fn smoke_call() -> RecordedCall {
    task_call(
        "Smoke",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.25),
            float(0.5),
            int(120),
            float(2.0),
            float(0.785),
            float(0.1),
            float(4.5),
            float(2.0),
            float(2.0),
            float(2.0),
            float(1.5),
            float(2.0),
            int(1),
            int(3),
            float(0.7),
            float(2.5),
            float(0.25),
            float(0.5),
            float(0.15),
            float(30.0),
            string("1"),
            ident("TRUE"),
        ],
    )
}

/// Builds one complete synthetic `RainEffect` task call.
fn rain_call() -> RecordedCall {
    task_call(
        "RainEffect",
        9,
        vec![
            ident("TRUE"),
            float(50.0),
            float(20.0),
            string("1"),
            float(0.125),
        ],
    )
}

/// Builds one complete synthetic `MineField` task call.
fn mine_field_call() -> RecordedCall {
    task_call(
        "MineField",
        14,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            string("external.boom"),
            float(3.0),
            float(1.5),
            float(4.5),
            float(0.0),
            int(3),
            int(2),
            string("explo_02_m"),
            int(0),
            float(5.0),
            ident("TRUE"),
        ],
    )
}

/// Asserts the extracted smoke effect matches the synthetic smoke call.
fn assert_smoke_effect(smoke: &SmokeRecord) {
    assert_eq!(smoke.position.x, 1.0);
    assert_eq!(smoke.shape.alpha, 0.25);
    assert_eq!(smoke.shape.gamma, 0.5);
    assert_eq!(smoke.shape.particle_count, 120);
    assert_eq!(smoke.shape.radius, 2.0);
    assert_eq!(smoke.shape.max_random_angle, 0.785);
    assert_eq!(smoke.shape.min_velocity, 0.1);
    assert_eq!(smoke.shape.max_velocity, 4.5);
    assert_eq!(smoke.colour.red, 2.0);
    assert_eq!(smoke.lifecycle.life_time, 1.5);
    assert_eq!(smoke.lifecycle.fade_time, 2.0);
    assert_eq!(smoke.lifecycle.fade_mode, 1);
    assert_eq!(smoke.lifecycle.sprite_index, 3);
    assert_eq!(smoke.lifecycle.particle_size, 0.7);
    assert_eq!(smoke.lifecycle.particle_size_delta, 2.5);
    assert_eq!(smoke.lifecycle.min_rotation_speed, 0.25);
    assert_eq!(smoke.lifecycle.max_rotation_speed, 0.5);
    assert_eq!(smoke.lifecycle.intensity, 0.15);
    assert_eq!(smoke.lifecycle.initial_generate_factor, 30.0);
    assert_eq!(smoke.lifecycle.generate_factor, "1");
    assert!(smoke.lifecycle.move_particles);
}

/// Asserts the extracted rain effect matches the synthetic rain call.
fn assert_rain_effect(rain: &RainEffectRecord) {
    assert!(rain.is_rain);
    assert_eq!(rain.traceline_start, 50.0);
    assert_eq!(rain.traceline_end, 20.0);
    assert_eq!(rain.active_expression, "1");
    assert_eq!(rain.rain_alpha, 0.125);
}

/// Asserts the extracted mine field matches the synthetic mine-field call.
fn assert_mine_field(mine: &MineFieldRecord) {
    assert_eq!(mine.position.z, 3.0);
    assert_eq!(mine.explosion.explode_expression, "external.boom");
    assert_eq!(mine.explosion.explosion_radius, 3.0);
    assert_eq!(mine.explosion.explosion_falloff_radius, 1.5);
    assert_eq!(mine.explosion.explosion_damage_scale, 4.5);
    assert_eq!(mine.explosion.explosion_delay_seconds, 0.0);
    assert_eq!(mine.explosion.explosion_fragments, 3);
    assert_eq!(mine.explosion.explosion_fireballs, 2);
    assert_eq!(mine.explosion.explosion_sound, "explo_02_m");
    assert_eq!(mine.explosion.explode_close_to_task_id, 0);
    assert_eq!(mine.explosion.explosion_interval_seconds, 5.0);
    assert!(mine.explosion.snap_explosion_to_ground);
}

#[test]
fn extracts_smoke_rain_and_mine_field_records() {
    let data =
        super::extract_with(vec![smoke_call(), rain_call(), mine_field_call()]).expect("extract");

    assert_eq!(data.effect_state.smoke_effects.len(), 1);

    assert_smoke_effect(&data.effect_state.smoke_effects[0]);

    assert_eq!(data.effect_state.rain_effects.len(), 1);

    assert_rain_effect(&data.effect_state.rain_effects[0]);

    assert_eq!(data.effect_state.mine_fields.len(), 1);

    assert_mine_field(&data.effect_state.mine_fields[0]);
}

#[test]
fn effect_task_declarations_validate_against_owner_schemas() {
    for task_type in [
        TaskType::Smoke,
        TaskType::RainEffect,
        TaskType::MineField,
        TaskType::ExplodeObject,
    ] {
        let fields = task_fields(task_type).expect("effect schema");
        let declaration = super::schema::declaration_for(task_type, fields);
        let data = super::extract_with(vec![
            declaration,
            match task_type {
                TaskType::Smoke => smoke_call(),
                TaskType::RainEffect => rain_call(),
                TaskType::MineField => mine_field_call(),
                TaskType::ExplodeObject => super::tests_explode_call(),
                _ => unreachable!(),
            },
        ])
        .unwrap_or_else(|error| panic!("{task_type}: {error}"));

        assert_eq!(
            data.summary_state.unknown_declaration_types,
            Vec::<String>::new()
        );
    }
}

/// Builds a `RainEffect` call with a non-numeric rain alpha argument.
fn rain_with_invalid_alpha_call() -> RecordedCall {
    task_call(
        "RainEffect",
        1,
        vec![
            ident("TRUE"),
            float(50.0),
            float(20.0),
            string("1"),
            string("not-a-number"),
        ],
    )
}

/// Builds a `MineField` call with a non-boolean snap-explosion flag argument.
fn mine_with_invalid_bool_call() -> RecordedCall {
    task_call(
        "MineField",
        2,
        vec![
            float(0.0),
            float(0.0),
            float(0.0),
            string("TRUE"),
            float(1.0),
            float(1.0),
            float(1.0),
            float(0.0),
            int(1),
            int(1),
            string("explo"),
            int(0),
            float(1.0),
            string("TRUE"),
        ],
    )
}

#[test]
fn malformed_effect_tasks_fail_closed_with_field_diagnostics() {
    let short = task_call("Smoke", -1, vec![float(0.0)]);
    let error = super::extract_with(vec![short]).expect_err("short smoke");

    assert_eq!(error.kind(), MissionErrorKind::MalformedCallback);
    assert!(error.reason().contains("Position"), "{}", error.reason());

    let bad_rain = rain_with_invalid_alpha_call();
    let error = super::extract_with(vec![bad_rain]).expect_err("bad rain alpha");

    assert_eq!(error.kind(), MissionErrorKind::InvalidValue);
    assert!(error.reason().contains("Rain Alpha"), "{}", error.reason());

    let bad_mine = mine_with_invalid_bool_call();
    let error = super::extract_with(vec![bad_mine]).expect_err("bad mine bool");

    assert_eq!(error.kind(), MissionErrorKind::InvalidValue);
    assert!(
        error.reason().contains("Snap explosion to ground"),
        "{}",
        error.reason()
    );
}
