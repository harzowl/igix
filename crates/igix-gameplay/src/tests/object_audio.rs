//! Authored generator, radio, siren and alarm-light sound/model tests.

use igix_task::Scalar;

use crate::flow::{MissionFlowRuntime, MissionObjectEvent};
use crate::mission::GameplayTaskRecord;
use crate::tests::fixtures::{
    FixtureArg, ambient_area_task_values, float, manifest_args, recorded, symbol, text,
};
use crate::tests::flow_support::{
    container_with_child, flow_declaration, flow_task_record, runtime_from_calls,
};
use crate::tests::gameplay_fields as fields;
use crate::tests::object_support::{
    bool_symbol as flag, generator_fields, object_model_fields, runtime_from, selected_model,
    set_bool_symbol, try_runtime_from,
};

/// Builds a generator record with authored sound and backup fields.
fn generator_task(backup: bool, seconds: f32) -> GameplayTaskRecord {
    fields::gameplay_record(
        50,
        "Generator",
        generator_fields(
            backup,
            seconds,
            "gen_run",
            "gen_shutdown",
            "GEN",
            "GEN_BROKEN",
        ),
    )
}

/// Builds a radio record with four sounds and shutdown sound.
fn radio_task() -> GameplayTaskRecord {
    let mut values = vec![
        fields::gameplay_expression("On expression", "external.radio"),
        fields::gameplay_expression("Explosion expression", "external.boom"),
    ];

    values.extend(fields::gameplay_explosion_fields(0.0));
    values.extend(object_model_fields("RADIO", "RADIO_BROKEN"));
    values.extend([
        fields::gameplay_text("Radio sound 0", "radio_a"),
        fields::gameplay_text("Radio sound 1", "radio_b"),
        fields::gameplay_text("Radio sound 2", "radio_c"),
        fields::gameplay_text("Radio sound 3", "radio_d"),
        fields::gameplay_text("Shutdown sound", "radio_stop"),
    ]);

    fields::gameplay_record(51, "Radio", values)
}

/// Builds a siren record with working and faulty sounds.
fn siren_task() -> GameplayTaskRecord {
    let mut values = vec![
        fields::gameplay_expression("On Expression", "external.siren"),
        fields::gameplay_expression("Explosion expression", "external.boom"),
    ];

    values.extend(fields::gameplay_explosion_fields(0.0));
    values.extend(object_model_fields("SIREN", "SIREN_BROKEN"));
    values.extend([
        fields::gameplay_text("Working Sound", "siren_work"),
        fields::gameplay_text("Faulty Sound", "siren_fault"),
    ]);

    fields::gameplay_record(52, "Siren", values)
}

/// Builds an alarm-light record with state models and sounds.
fn alarm_light_task() -> GameplayTaskRecord {
    fields::gameplay_record(
        53,
        "AlarmLight",
        vec![
            fields::gameplay_expression("On expression", "external.light"),
            fields::gameplay_text("On model", "LIGHT_ON"),
            fields::gameplay_text("Off model", "LIGHT_OFF"),
            fields::gameplay_text("Destroyde model", "LIGHT_BROKEN"),
            fields::gameplay_text("On sound", "light_on"),
            fields::gameplay_text("Explode sound", "light_boom"),
        ],
    )
}

/// Returns active persistent object sound names in task order.
fn drive_sounds(runtime: &MissionFlowRuntime) -> Vec<String> {
    runtime
        .object_sound_drives()
        .into_iter()
        .map(|drive| drive.playback.sound_name)
        .collect()
}

/// Returns whether one drained event list contains a named object sound.
fn has_sound(events: &[MissionObjectEvent], expected: &str) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            MissionObjectEvent::ObjectSound { sound_name, .. } if sound_name == expected
        )
    })
}

#[test]
fn generator_run_shutdown_and_backup_timer_follow_authored_fields() {
    let mut runtime = runtime_from(vec![generator_task(false, 0.0)]);

    set_bool_symbol(&mut runtime, "external.power", true);
    runtime.step().expect("generator start");
    assert!(flag(&runtime, "Generator_50.isOn"));
    assert_eq!(drive_sounds(&runtime), vec!["gen_run"]);

    set_bool_symbol(&mut runtime, "external.power", false);
    runtime.step().expect("generator stop");
    assert!(!flag(&runtime, "Generator_50.isOn"));
    assert!(drive_sounds(&runtime).is_empty());
    assert!(has_sound(&runtime.drain_object_events(), "gen_shutdown"));

    let mut backup = runtime_from(vec![generator_task(true, 0.1)]);

    set_bool_symbol(&mut backup, "external.power", false);

    for _ in 0..3 {
        backup.step().expect("backup wait");
    }

    assert!(!flag(&backup, "Generator_50.isOn"));
    backup.step().expect("backup power");
    assert!(flag(&backup, "Generator_50.isOn"));
    assert_eq!(drive_sounds(&backup), vec!["gen_run"]);
}

#[test]
fn siren_switches_between_authored_working_and_faulty_sounds() {
    let mut runtime = runtime_from(vec![siren_task()]);

    set_bool_symbol(&mut runtime, "external.siren", true);
    runtime.step().expect("siren on");
    assert_eq!(drive_sounds(&runtime), vec!["siren_work"]);

    set_bool_symbol(&mut runtime, "external.boom", true);
    runtime.step().expect("siren explode");
    assert!(flag(&runtime, "Siren_52.isExploded"));
    assert_eq!(drive_sounds(&runtime), vec!["siren_fault"]);

    set_bool_symbol(&mut runtime, "external.siren", false);
    runtime.step().expect("siren off");
    assert!(drive_sounds(&runtime).is_empty());
}

#[test]
fn alarm_light_tracks_expression_models_sounds_and_destruction() {
    let mut runtime = runtime_from(vec![alarm_light_task()]);

    set_bool_symbol(&mut runtime, "external.light", false);
    runtime.step().expect("light off");
    assert!(!flag(&runtime, "AlarmLight_53.isOn"));
    assert_eq!(selected_model(&runtime, 53).as_deref(), Some("LIGHT_OFF"));
    assert!(drive_sounds(&runtime).is_empty());

    set_bool_symbol(&mut runtime, "external.light", true);
    runtime.step().expect("light on");
    assert!(flag(&runtime, "AlarmLight_53.isOn"));
    assert_eq!(selected_model(&runtime, 53).as_deref(), Some("LIGHT_ON"));
    assert_eq!(drive_sounds(&runtime), vec!["light_on"]);

    runtime
        .set_task_flag("AlarmLight", 53, "isDestroyed", true)
        .expect("destroy light");
    runtime.step().expect("destroyed step");
    assert_eq!(
        selected_model(&runtime, 53).as_deref(),
        Some("LIGHT_BROKEN")
    );
    assert!(drive_sounds(&runtime).is_empty());
    assert!(has_sound(&runtime.drain_object_events(), "light_boom"));
}

#[test]
fn radio_schedules_authored_sound_group_and_shutdown_sound() {
    let mut runtime = runtime_from(vec![radio_task()]);
    let choices = ["radio_a", "radio_b", "radio_c", "radio_d"];

    set_bool_symbol(&mut runtime, "external.radio", true);
    runtime.step().expect("radio on");

    let first = runtime.drain_object_events();

    assert!(first.iter().any(|event| matches!(
        event,
        MissionObjectEvent::ObjectSound { sound_name, .. }
            if choices.contains(&sound_name.as_str())
    )));

    let mut repeats = 0;

    for _ in 0..310 {
        runtime.step().expect("radio interval");
        repeats += runtime
            .drain_object_events()
            .iter()
            .filter(|event| matches!(event, MissionObjectEvent::ObjectSound { .. }))
            .count();
    }

    assert!(repeats >= 1);
    set_bool_symbol(&mut runtime, "external.radio", false);
    runtime.step().expect("radio off");
    assert!(has_sound(&runtime.drain_object_events(), "radio_stop"));
}

#[test]
fn object_sound_fields_fail_closed_when_missing() {
    let mut generator = generator_task(false, 0.0);

    generator.fields.retain(|field| field.name != "Run sound");

    let error = try_runtime_from(vec![generator]).expect_err("missing run sound");

    assert!(error.reason().contains("Run sound"), "{}", error.reason());

    let mut alarm = alarm_light_task();

    alarm.fields.retain(|field| field.name != "On sound");

    let error = try_runtime_from(vec![alarm]).expect_err("missing on sound");

    assert!(error.reason().contains("On sound"), "{}", error.reason());
}

#[test]
fn train_play_sound_expression_gates_runtime_flag() {
    let mut runtime = runtime_from(vec![fields::gameplay_record(
        54,
        "Train",
        vec![fields::gameplay_expression(
            "Play Sound",
            "external.train_sound",
        )],
    )]);

    set_bool_symbol(&mut runtime, "external.train_sound", false);
    runtime.step().expect("train sound off");
    assert!(!flag(&runtime, "Train_54.isPlaySound"));

    set_bool_symbol(&mut runtime, "external.train_sound", true);
    runtime.step().expect("train sound on");
    assert!(flag(&runtime, "Train_54.isPlaySound"));
}

#[test]
fn rotating_object_honors_expression_sound_clock_and_destructable() {
    let task = fields::gameplay_record(
        55,
        "RotatingObject",
        vec![
            fields::gameplay_expression("On expression", "external.rotate"),
            fields::gameplay_text("Rotate sound", "rotate_loop"),
            fields::gameplay_bool("Destructable", true),
        ],
    );
    let mut runtime = runtime_from(vec![task]);

    set_bool_symbol(&mut runtime, "external.rotate", true);
    runtime.step().expect("rotate on");
    assert!(flag(&runtime, "RotatingObject_55.isOn"));
    assert_eq!(drive_sounds(&runtime), vec!["rotate_loop"]);

    let active_seconds = runtime.rotating_object_clocks()[0].active_seconds;
    assert!(active_seconds > 0.0);

    set_bool_symbol(&mut runtime, "external.rotate", false);
    runtime.step().expect("rotate off");
    assert!(!flag(&runtime, "RotatingObject_55.isOn"));
    assert!(drive_sounds(&runtime).is_empty());
    assert_eq!(
        runtime.rotating_object_clocks()[0].active_seconds,
        active_seconds
    );

    runtime
        .set_task_flag("RotatingObject", 55, "isDestroyed", true)
        .expect("destroy rotating object");
    runtime.step().expect("destroyed rotation step");
    assert!(flag(&runtime, "RotatingObject_55.isDestroyed"));
    assert!(!flag(&runtime, "RotatingObject_55.isOn"));
}

#[test]
fn vehicle_play_sound_expression_gates_runtime_flag() {
    let task = fields::gameplay_record(
        60,
        "Car",
        vec![fields::gameplay_expression(
            "Play sound",
            "external.vehicle_sound",
        )],
    );
    let mut runtime = runtime_from(vec![task]);

    set_bool_symbol(&mut runtime, "external.vehicle_sound", false);
    runtime.step().expect("vehicle sound off");
    assert_eq!(runtime.vehicle_play_sound(0), Some(false));

    set_bool_symbol(&mut runtime, "external.vehicle_sound", true);
    runtime.step().expect("vehicle sound on");
    assert_eq!(runtime.vehicle_play_sound(0), Some(true));
}

/// Builds AmbientArea fields with one authored sound-name list.
fn ambient_area_fields(sound_def: &str) -> Vec<crate::mission::GameplayField> {
    ambient_area_fields_with_delay(sound_def, 0.0, 0.0)
}

/// Builds AmbientArea fields with authored minimum and random delays.
fn ambient_area_fields_with_delay(
    sound_def: &str,
    min_delay: f32,
    random_wait: f32,
) -> Vec<crate::mission::GameplayField> {
    vec![
        fields::gameplay_position("Position", 0.0, 0.0, 0.0),
        fields::gameplay_orientation("Orientation"),
        fields::gameplay_field(
            "Size",
            "Real64x3",
            crate::mission::GameplayFieldValue::Triple {
                first: 10.0,
                second: 10.0,
                third: 10.0,
            },
        ),
        fields::gameplay_float("Min Delay", min_delay),
        fields::gameplay_float("Random wait", random_wait),
        fields::gameplay_text("SoundDef", sound_def),
    ]
}

#[test]
fn ambient_area_fades_and_schedules_authored_sounds() {
    let mut runtime = runtime_from(vec![fields::gameplay_record(
        90,
        "AmbientArea",
        ambient_area_fields("wind_1, rain_2"),
    )]);

    runtime.set_ambient_listener(Some(crate::player::WorldVector::ZERO));

    for _ in 0..21 {
        runtime.step().expect("ambient step");
    }

    let sounds = runtime.ambient_area_sounds();

    assert_eq!(sounds.len(), 1);
    assert!(matches!(sounds[0].sound_name.as_str(), "wind_1" | "rain_2"));
    assert_eq!(sounds[0].raw_task_index, 0);
    assert!((sounds[0].volume - 1.0).abs() < 1.0e-6);
    assert_eq!(sounds[0].position, crate::player::WorldVector::ZERO);
    assert_eq!(sounds[0].generation, 1);

    runtime.set_ambient_listener(Some(crate::player::WorldVector::horizontal(20.0, 0.0)));

    for _ in 0..21 {
        runtime.step().expect("ambient fade step");
    }

    assert!(runtime.ambient_area_sounds().is_empty());
}

#[test]
fn ambient_area_delay_counts_down_at_real_game_time() {
    let mut runtime = runtime_from(vec![fields::gameplay_record(
        93,
        "AmbientArea",
        ambient_area_fields_with_delay("wind_1", 1.0, 0.0),
    )]);

    runtime.set_ambient_listener(Some(crate::player::WorldVector::ZERO));

    for _ in 0..60 {
        runtime.advance(1.0 / 60.0).expect("ambient time step");
    }

    assert!(
        runtime.ambient_area_sounds().is_empty(),
        "one-second ambient delay must not elapse in half a second"
    );

    runtime
        .advance(1.0 / 60.0)
        .expect("ambient delay completion");

    assert_eq!(runtime.ambient_area_sounds().len(), 1);
}

/// Builds the shared conditional-container declaration.
fn container_declaration() -> igix_qvm::RecordedCall {
    flow_declaration(
        "ConditionalContainer",
        &[
            ("Condition", "VarString"),
            ("Run at start", "VarString"),
            ("Run at stop", "VarString"),
        ],
    )
}

/// Builds the complete canonical `Heli` declaration.
fn heli_declaration() -> igix_qvm::RecordedCall {
    flow_declaration(
        "Heli",
        &[
            ("Position", "ObjectPos"),
            ("Orientation", "Real32x9"),
            ("Original Thrust", "Real32"),
            ("Speed", "Real32x3"),
            ("Model", "String16"),
            ("Collision detection", "bool8"),
            ("Force Z", "bool8"),
            ("Open door", "VarString"),
            ("Can fire", "VarString"),
            ("Play sound", "VarString"),
            ("ViewCone Alpha (degrees)", "Degrees"),
            ("ViewCone Gamma (degrees)", "Degrees"),
            ("ViewCone Length (meter)", "Real32"),
        ],
    )
}

/// Builds canonical `Heli` task values with one authored `Play sound` expression.
fn heli_task_values(play_sound: &str) -> Vec<FixtureArg> {
    let mut values: Vec<FixtureArg> = (0..10).map(|_| float(0.0)).collect();

    values.push(text("709_01_1"));
    values.push(symbol("TRUE"));
    values.push(symbol("FALSE"));
    values.extend([text(""), text(""), text(play_sound)]);
    values.extend([float(180.0), float(360.0), float(60.0)]);

    values
}

/// Builds one runtime whose final task is wrapped in a gated container.
fn container_gated_runtime(mut calls: Vec<igix_qvm::RecordedCall>) -> MissionFlowRuntime {
    calls.insert(0, recorded("DefineMission", &manifest_args()));
    calls.push(container_with_child(3901, "external.open"));

    runtime_from_calls(&calls)
}

#[test]
fn ambient_area_waits_for_enabled_ancestor_container() {
    let mut runtime = container_gated_runtime(vec![
        flow_declaration(
            "AmbientArea",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Size", "Real64x3"),
                ("Min Delay", "Real64"),
                ("Random wait", "Real64"),
                ("SoundDef", "String256"),
            ],
        ),
        container_declaration(),
        flow_task_record(
            -1,
            "AmbientArea",
            "helicopter bys",
            &ambient_area_task_values("heli_by_01"),
        ),
    ]);

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.set_ambient_listener(Some(crate::player::WorldVector::ZERO));

    for _ in 0..25 {
        runtime.step().expect("hidden ambient step");
    }

    assert!(!runtime.raw_task_container_enabled(0));
    assert!(runtime.ambient_area_sounds().is_empty());

    runtime.set_symbol("external.open", Scalar::Bool { value: true });
    runtime.step().expect("container enable step");
    runtime.step().expect("ambient start step");
    assert_eq!(runtime.ambient_area_sounds().len(), 1);

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.step().expect("container disable step");
    assert!(runtime.ambient_area_sounds().is_empty());
}

#[test]
fn vehicle_sound_gate_waits_for_enabled_ancestor_container() {
    let mut runtime = container_gated_runtime(vec![
        heli_declaration(),
        container_declaration(),
        flow_task_record(356, "Heli", "", &heli_task_values("external.sound")),
    ]);

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.set_symbol("external.sound", Scalar::Bool { value: true });
    runtime.step().expect("hidden heli step");
    assert_eq!(runtime.vehicle_play_sound(0), Some(false));

    runtime.set_symbol("external.open", Scalar::Bool { value: true });
    runtime.step().expect("container enable step");
    runtime.step().expect("heli sound step");
    assert_eq!(runtime.vehicle_play_sound(0), Some(true));

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.step().expect("container disable step");
    assert_eq!(runtime.vehicle_play_sound(0), Some(false));
}

/// Builds the complete RotatingObject declaration used by container tests.
fn rotating_object_declaration() -> igix_qvm::RecordedCall {
    flow_declaration(
        "RotatingObject",
        &[
            ("Position", "ObjectPos"),
            ("Orientation", "Real32x9"),
            ("Model", "String16"),
            ("Rotate sound", "String16"),
            ("Degrees per second X-axis", "Degrees"),
            ("Degrees per second Y-axis", "Degrees"),
            ("Degrees per second Z-axis", "Degrees"),
            ("Acceleration, degrees per second X-axis", "Degrees"),
            ("Acceleration, degrees per second Y-axis", "Degrees"),
            ("Acceleration, degrees per second Z-axis", "Degrees"),
            ("Destructable", "bool8"),
            ("On expression", "VarString"),
        ],
    )
}

/// Builds one stationary rotating-object task with an external rotate gate.
fn rotating_object_values() -> Vec<FixtureArg> {
    let mut values = Vec::new();

    for _ in 0..6 {
        values.push(float(0.0));
    }

    values.extend([
        text(""),
        text("rotate_loop"),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        symbol("TRUE"),
        text("external.rotate"),
    ]);

    values
}

/// Builds one rotating object inside the shared conditional container.
fn hidden_rotating_object_runtime() -> MissionFlowRuntime {
    container_gated_runtime(vec![
        rotating_object_declaration(),
        container_declaration(),
        flow_task_record(56, "RotatingObject", "", &rotating_object_values()),
    ])
}

#[test]
fn hidden_object_sound_loop_and_state_gate_on_ancestor_container() {
    let mut runtime = hidden_rotating_object_runtime();

    runtime.set_symbol("external.open", Scalar::Bool { value: true });
    runtime.set_symbol("external.rotate", Scalar::Bool { value: true });
    runtime.step().expect("container enable step");
    runtime.step().expect("rotating object start step");
    assert_eq!(drive_sounds(&runtime), vec!["rotate_loop"]);
    assert!(runtime.rotating_object_clocks()[0].active_seconds > 0.0);

    runtime.set_symbol("external.open", Scalar::Bool { value: false });
    runtime.step().expect("container disable step");
    assert!(drive_sounds(&runtime).is_empty());
    runtime.step().expect("hidden object step");

    let frozen = runtime.rotating_object_clocks()[0].active_seconds;

    runtime.step().expect("hidden object step");
    assert_eq!(runtime.rotating_object_clocks()[0].active_seconds, frozen);

    runtime.set_symbol("external.open", Scalar::Bool { value: true });
    runtime.step().expect("container re-enable step");
    runtime.step().expect("rotating object resume step");
    assert_eq!(drive_sounds(&runtime), vec!["rotate_loop"]);
}

#[test]
fn ambient_area_fails_closed_on_missing_or_invalid_fields() {
    let missing_sound = ambient_area_fields("wind_1")
        .into_iter()
        .filter(|field| field.name != "SoundDef")
        .collect();
    let error = try_runtime_from(vec![fields::gameplay_record(
        91,
        "AmbientArea",
        missing_sound,
    )])
    .expect_err("missing sound def");

    assert!(error.reason().contains("SoundDef"), "{}", error.reason());

    let empty_sound = try_runtime_from(vec![fields::gameplay_record(
        92,
        "AmbientArea",
        ambient_area_fields(" "),
    )])
    .expect_err("empty sound def list");

    assert!(
        empty_sound.reason().contains("SoundDef"),
        "{}",
        empty_sound.reason()
    );
}

#[test]
fn vehicle_open_door_and_can_fire_expressions_gate_runtime_flags() {
    let task = fields::gameplay_record(
        61,
        "Car",
        vec![
            fields::gameplay_expression("Play sound", "TRUE"),
            fields::gameplay_expression("Open door", "external.vehicle_door"),
            fields::gameplay_expression("Can fire", "external.vehicle_fire"),
        ],
    );
    let mut runtime = runtime_from(vec![task]);

    set_bool_symbol(&mut runtime, "external.vehicle_door", true);
    set_bool_symbol(&mut runtime, "external.vehicle_fire", false);
    runtime.step().expect("vehicle gates");

    assert_eq!(runtime.vehicle_open_door(0), Some(true));
    assert_eq!(runtime.vehicle_can_fire(0), Some(false));

    set_bool_symbol(&mut runtime, "external.vehicle_door", false);
    set_bool_symbol(&mut runtime, "external.vehicle_fire", true);
    runtime.step().expect("vehicle gates toggled");

    assert_eq!(runtime.vehicle_open_door(0), Some(false));
    assert_eq!(runtime.vehicle_can_fire(0), Some(true));
}
