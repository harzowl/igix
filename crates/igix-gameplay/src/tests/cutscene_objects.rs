//! Cutscene-driven object visibility, explosion events and door pose tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::MissionObjectEvent;
use crate::tests::{
    fixtures::{float, manifest_args, recorded, symbol, text},
    flow_support::{flow_declaration, flow_task_record, runtime_from_calls},
    gameplay_fields::{
        gameplay_explosion_fields, gameplay_expression as expression, gameplay_record as record,
        gameplay_text as text_field,
    },
    object_support::runtime_from,
};

#[test]
fn holder_and_binocular_visibility_follow_script_expressions() {
    let mut runtime = runtime_from(vec![
        record(
            20,
            "AIStationaryGunHolder",
            vec![
                expression("On expression", "external.gun_on"),
                expression("Team expression", "1"),
                crate::tests::gameplay_fields::gameplay_float("Viewcone Alpha", 120.0),
                crate::tests::gameplay_fields::gameplay_float("Viewcone Gamma", 360.0),
                crate::tests::gameplay_fields::gameplay_float("Viewcone Length", 25.0),
            ],
        ),
        record(
            21,
            "BinocularOverlayHolder",
            vec![expression("Visible expression", "external.binocular")],
        ),
    ]);

    runtime.set_symbol("external.gun_on", Scalar::Bool { value: false });
    runtime.set_symbol("external.binocular", Scalar::Bool { value: false });
    runtime.step().expect("initial step");

    let visibilities = runtime.object_visibilities();

    assert_eq!(visibilities.len(), 2);
    assert!(visibilities.iter().all(|visibility| !visibility.visible));

    runtime.set_symbol("external.gun_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.binocular", Scalar::Bool { value: true });
    runtime.step().expect("visible step");

    let visibilities = runtime.object_visibilities();

    assert!(visibilities.iter().all(|visibility| visibility.visible));
    assert_eq!(
        runtime.symbol("AIStationaryGunHolder_20.isOn"),
        Some(Scalar::Bool { value: true })
    );
    assert_eq!(
        runtime.symbol("BinocularOverlayHolder_21.isVisible"),
        Some(Scalar::Bool { value: true })
    );
}

#[test]
fn explode_object_emits_detonation_event_once() {
    let mut fields = vec![expression("Explosion expression", "external.boom")];

    fields.extend(gameplay_explosion_fields(0.0));
    fields.extend([
        text_field("Model", "tank"),
        text_field("Destroyed model", "wreck"),
    ]);

    let mut runtime = runtime_from(vec![record(30, "ExplodeObject", fields)]);

    runtime.set_symbol("external.boom", Scalar::Bool { value: true });
    runtime.step().expect("explosion step");

    let events = runtime.drain_object_events();

    assert!(events.contains(&MissionObjectEvent::ExplodeObjectExploded { task_id: 30 }));
    runtime.step().expect("latched explosion step");
    assert!(runtime.drain_object_events().is_empty());
}

/// Builds synthetic mission calls with one typed sliding Door task.
fn door_calls() -> Vec<RecordedCall> {
    let fields = [
        ("Position start", "ObjectPos"),
        ("Position stop X", "Real32"),
        ("Position stop Y", "Real32"),
        ("Position slider", "Real32"),
        ("Orientation", "Real32x9"),
        ("Model", "String16"),
        ("Max angle", "Real32"),
        ("Open time", "Real32"),
        ("Pickable", "bool8"),
        ("Pick lock time (s)", "Real32"),
        ("Locked expression", "VarString"),
        ("Open door expression", "VarString"),
        ("Close door expression", "VarString"),
        ("Open sound", "String16"),
        ("Close sound", "String16"),
        ("Move sound", "String16"),
    ];
    let values = [
        float(4096.0),
        float(0.0),
        float(0.0),
        float(2.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("500_01_1"),
        float(0.0),
        float(0.1),
        symbol("FALSE"),
        float(4.0),
        text(""),
        text("external.door_open"),
        text(""),
        text("door_open"),
        text("door_close"),
        text("door_move"),
    ];

    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration("Door", &fields),
        flow_task_record(400, "Door", "Door_400", &values),
    ]
}

#[test]
fn door_open_expression_moves_loaded_slide_pose() {
    let mut runtime = runtime_from_calls(&door_calls());

    runtime.set_symbol("external.door_open", Scalar::Bool { value: false });
    runtime.step().expect("closed step");

    let closed = runtime.scripted_object_poses();

    assert_eq!(closed.len(), 1);
    assert!((closed[0].position.x - 1.0).abs() < 1.0e-6);
    assert!(runtime.drain_object_events().is_empty());

    runtime.set_symbol("external.door_open", Scalar::Bool { value: true });
    runtime.step().expect("opening start step");
    assert!(runtime.drain_object_events().is_empty());
    assert!(has_door_move_drive(&runtime));

    let open_events = drain_door_steps(&mut runtime, 3);
    let opened = runtime.scripted_object_poses();

    assert!((opened[0].position.x - 3.0).abs() < 1.0e-3);
    crate::tests::assert_object_sound_event(&open_events, "door_open");
    assert!(door_cue_at_closed_position(&open_events, "door_open"));
    assert!(runtime.object_sound_drives().is_empty());

    runtime.set_symbol("external.door_open", Scalar::Bool { value: false });
    runtime.apply_interaction(400, "use").expect("close door");
    runtime.step().expect("closing start step");
    assert!(runtime.drain_object_events().is_empty());
    assert!(has_door_move_drive(&runtime));

    let close_events = drain_door_steps(&mut runtime, 3);

    crate::tests::assert_object_sound_event(&close_events, "door_close");
    assert!(runtime.object_sound_drives().is_empty());
}

/// Advances one door runtime and collects object events for each tick.
fn drain_door_steps(
    runtime: &mut crate::flow::MissionFlowRuntime,
    ticks: usize,
) -> Vec<MissionObjectEvent> {
    let mut events = Vec::new();

    for _ in 0..ticks {
        runtime.step().expect("door step");
        events.extend(runtime.drain_object_events());
    }

    events
}

/// Reports whether a door's persistent move sound is active.
fn has_door_move_drive(runtime: &crate::flow::MissionFlowRuntime) -> bool {
    runtime
        .object_sound_drives()
        .iter()
        .any(|drive| drive.playback.sound_name == "door_move")
}

/// Reports whether an object cue was emitted at the authored door position.
fn door_cue_at_closed_position(events: &[MissionObjectEvent], expected: &str) -> bool {
    events
        .iter()
        .find_map(|event| match event {
            MissionObjectEvent::ObjectSound {
                sound_name,
                position,
                ..
            } if sound_name == expected => Some(*position),
            _ => None,
        })
        .is_some_and(|position| (position.x - 1.0).abs() < 1.0e-6)
}
