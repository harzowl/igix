//! Native elevator, security-camera and guard-generator behavior tests.

use igix_mission::MissionData;
use igix_task::Scalar;

use crate::flow::{MissionFlowRuntime, MissionObjectEvent};
use crate::mission::{GameplayFieldValue, MissionGameplayData};
use crate::player::WorldVector;
use crate::tests::fixtures::{FixtureArg, float, int, manifest_args, recorded, symbol, text};
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression, gameplay_field as field,
    gameplay_float as float_field, gameplay_int as int_field,
    gameplay_orientation as orientation_field, gameplay_position as position_field,
    gameplay_text as text_field, indexed_gameplay_record,
};

fn task_new(task_id: i32, type_name: &str, fields: Vec<FixtureArg>) -> igix_qvm::RecordedCall {
    let mut args = vec![int(task_id), text(type_name), text("")];

    args.extend(fields);

    recorded("Task_New", &args)
}

fn spline_arguments(units: usize) -> Vec<FixtureArg> {
    let mut fields = vec![
        symbol("TRUE"),
        symbol("FALSE"),
        symbol("FALSE"),
        symbol("FALSE"),
        int(1),
        int(0),
    ];

    fields.extend(vec![float(0.0); 10]);

    for _ in 0..units {
        fields.push(FixtureArg::Nested { calls: Vec::new() });
    }

    fields
}

fn waypoint_arguments(z: f32) -> Vec<FixtureArg> {
    vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(z),
        text(""),
        text(""),
        int(1),
        symbol("FALSE"),
        symbol("FALSE"),
        symbol("FALSE"),
    ]
}

fn elevator_raw_arguments() -> Vec<FixtureArg> {
    let mut fields = vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("200_01_1"),
        int(10),
        symbol("TRUE"),
        symbol("FALSE"),
        float(0.0),
        float(5.0),
        float(1.0),
        text(""),
        text(""),
        text("external.start"),
        text("external.floor0"),
        text("external.floor1"),
    ];

    fields.extend(vec![text(""); 12]);

    fields
}

fn elevator_projected_fields() -> Vec<crate::mission::GameplayField> {
    vec![
        position_field("Position", 0.0, 0.0, 0.0),
        orientation_field("Orientation"),
        field(
            "Model",
            "String16",
            GameplayFieldValue::Text {
                value: "200_01_1".to_owned(),
            },
        ),
        int_field("SplineObj taskid", 10),
        bool_field("Linear", true),
        bool_field("Force orientation", false),
        float_field("Pos", 0.0),
        float_field("Max speed", 5.0),
        float_field("Speed inertia", 1.0),
        expression("Can start", "external.start"),
        expression("Wanted floor 0", "external.floor0"),
        expression("Wanted floor 1", "external.floor1"),
        field(
            "Start sound",
            "String16",
            GameplayFieldValue::Text {
                value: "elevator_start".to_owned(),
            },
        ),
        field(
            "Move sound",
            "String16",
            GameplayFieldValue::Text {
                value: "elevator_move".to_owned(),
            },
        ),
        field(
            "Stop sound",
            "String16",
            GameplayFieldValue::Text {
                value: "elevator_stop".to_owned(),
            },
        ),
    ]
}

fn elevator_runtime() -> MissionFlowRuntime {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        task_new(11, "SplineObjWaypoint", waypoint_arguments(0.0)),
        task_new(12, "SplineObjWaypoint", waypoint_arguments(4096.0)),
        task_new(10, "SplineObj", spline_arguments(2)),
        task_new(20, "Elevator", elevator_raw_arguments()),
    ];
    let data = MissionData::extract(&calls).expect("elevator mission data");
    let projected = MissionGameplayData {
        tasks: vec![indexed_gameplay_record(
            3,
            20,
            "Elevator",
            elevator_projected_fields(),
        )],
    };
    let mut runtime = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("elevator runtime");

    runtime.set_symbol("external.start", Scalar::Bool { value: true });
    runtime.set_symbol("external.floor0", Scalar::Bool { value: false });
    runtime.set_symbol("external.floor1", Scalar::Bool { value: true });

    runtime
}

#[test]
fn elevator_travels_authored_spline_floors_and_emits_arrival() {
    let mut runtime = elevator_runtime();
    let initial = runtime.elevator_pose(20).expect("elevator pose");

    assert!(!initial.moving);
    assert_eq!(initial.current_floor, 0);

    runtime.step().expect("start elevator");
    assert!(matches!(
        runtime.symbol("Elevator_20.isStart"),
        Some(Scalar::Bool { value: true })
    ));

    let start_events = runtime.drain_object_events();

    crate::tests::assert_object_sound_event(&start_events, "elevator_start");
    assert!(
        !start_events.iter().any(|event| matches!(
            event,
            MissionObjectEvent::ObjectSound { sound_name, .. } if sound_name == "elevator_move"
        )),
        "elevator move sound is a persistent loop, not a one-shot event"
    );
    assert!(
        runtime
            .object_sound_drives()
            .iter()
            .any(|drive| drive.playback.sound_name == "elevator_move"),
        "elevator move loop must run while traveling"
    );

    let (arrived, stopped) = travel_elevator(&mut runtime);
    let done = runtime.elevator_pose(20).expect("arrived pose");

    assert!(arrived);
    assert!(stopped);
    assert!(!done.moving);
    assert!(runtime.object_sound_drives().is_empty());
    assert_eq!(done.current_floor, 1);
    assert!((done.position.y - 1.0).abs() < 1.0e-4);
    assert!(matches!(
        runtime.symbol("Elevator_20.vFloor"),
        Some(Scalar::Float { value }) if (value - 1.0).abs() < 1.0e-6
    ));
    assert!(matches!(
        runtime.symbol("Elevator_20.vLastFloor"),
        Some(Scalar::Float { value }) if value.abs() < 1.0e-6
    ));
}

/// Advances the synthetic elevator until it reaches floor one.
fn travel_elevator(runtime: &mut MissionFlowRuntime) -> (bool, bool) {
    let mut arrived = false;
    let mut stopped = false;

    for _ in 0..400 {
        runtime.step().expect("elevator travel");

        for event in runtime.drain_object_events() {
            if matches!(
                event,
                MissionObjectEvent::ElevatorArrived {
                    task_id: 20,
                    floor: 1
                }
            ) {
                arrived = true;
            }

            if matches!(
                event,
                MissionObjectEvent::ObjectSound { sound_name, .. } if sound_name == "elevator_stop"
            ) {
                stopped = true;
            }
        }

        if arrived {
            break;
        }
    }

    (arrived, stopped)
}

/// Builds raw SCamera task fields for the synthetic security-camera fixture.
fn scamera_arguments() -> Vec<FixtureArg> {
    vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("313_01_1"),
        float(0.0),
        float(0.0),
        text("313_02_1"),
        text("313_03_1"),
        int(0),
        int(0),
        int(0),
        float(0.0),
        int(90),
        int(90),
        float(10.0),
        text("1"),
    ]
}

/// Builds projected SCamera gameplay fields for the synthetic camera fixture.
fn scamera_projected_fields() -> Vec<crate::mission::GameplayField> {
    vec![
        position_field("Holder Position", 0.0, 0.0, 0.0),
        float_field("Holder Gamma", 0.0),
        float_field("Camera Alpha", 0.0),
        float_field("Camera Gamma", 0.0),
        int_field("Rotate Gamma Right (d)", 0),
        int_field("Rotate Gamma Left (d)", 0),
        int_field("Rotate Gamma Speed (d/s)", 0),
        float_field("Gamma Delay (s)", 0.0),
        int_field("Viewcone Alpha (d)", 90),
        int_field("Viewcone Gamma (d)", 90),
        float_field("Viewcone length (m)", 10.0),
        text_field("Camera Model", ""),
        text_field("Camera Destroyed Model", ""),
        expression("On Expression", "1"),
    ]
}

fn scamera_runtime() -> MissionFlowRuntime {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        task_new(30, "SCamera", scamera_arguments()),
    ];
    let data = MissionData::extract(&calls).expect("camera mission data");
    let projected = MissionGameplayData {
        tasks: vec![indexed_gameplay_record(
            0,
            30,
            "SCamera",
            scamera_projected_fields(),
        )],
    };
    let mut runtime = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("camera runtime");

    runtime.set_scamera_observer(Some(WorldVector::horizontal(5.0, 0.0)));

    runtime
}

#[test]
fn scamera_detects_observer_inside_cone_after_delay_and_respects_los() {
    let mut runtime = scamera_runtime();

    runtime
        .set_scamera_line_of_sight(30, true)
        .expect("clear sight");

    for _ in 0..90 {
        runtime.step().expect("camera sweep");
    }

    assert!(matches!(
        runtime.symbol("SCamera_30.isDetection"),
        Some(Scalar::Bool { value: true })
    ));
    assert!(matches!(
        runtime.symbol("SCamera_30.nDetectionTime"),
        Some(Scalar::Int { value: 0 })
    ));

    runtime
        .set_scamera_line_of_sight(30, false)
        .expect("blocked sight");
    runtime.step().expect("blocked camera step");

    assert!(matches!(
        runtime.symbol("SCamera_30.isDetection"),
        Some(Scalar::Bool { value: false })
    ));
    assert!(matches!(
        runtime.symbol("SCamera_30.isLastDetection"),
        Some(Scalar::Bool { value: true })
    ));

    let pose = runtime.scamera_poses();
    assert_eq!(pose.len(), 1);
    assert_eq!(pose[0].task_id, 30);
    assert!(pose[0].active);
}

fn guard_arguments() -> Vec<FixtureArg> {
    let mut fields = vec![
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        text("003_01_1"),
        int(1),
        int(1),
        int(-1),
    ];

    fields.extend([
        FixtureArg::Nested { calls: Vec::new() },
        FixtureArg::Nested { calls: Vec::new() },
    ]);

    fields
}

fn guard_runtime() -> MissionFlowRuntime {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        task_new(41, "HumanAI", vec![text("AITYPE_GUARD_AK"), int(2)]),
        task_new(40, "HumanSoldier", guard_arguments()),
        task_new(
            50,
            "GuardGenerator",
            vec![
                text("external.guard"),
                int(2),
                FixtureArg::Nested { calls: Vec::new() },
            ],
        ),
    ];
    let data = MissionData::extract(&calls).expect("guard mission data");
    let projected = MissionGameplayData {
        tasks: vec![indexed_gameplay_record(
            2,
            50,
            "GuardGenerator",
            vec![
                expression("Generate guards", "external.guard"),
                int_field("Max spawns", 2),
            ],
        )],
    };
    let mut runtime = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("guard runtime");

    runtime.set_symbol("external.guard", Scalar::Bool { value: true });

    runtime
}

fn assert_guard_spawn(events: &[MissionObjectEvent], instance_id: u64) {
    assert_eq!(events.len(), 1);

    let MissionObjectEvent::GuardSpawned {
        generator_task_id,
        template_soldier_raw_index,
        template_ai_raw_index,
        template_ai_task_id,
        instance_id: found,
    } = &events[0]
    else {
        panic!("expected guard spawn event");
    };

    assert_eq!(*generator_task_id, 50);
    assert_eq!(*template_soldier_raw_index, 1);
    assert_eq!(*template_ai_raw_index, 0);
    assert_eq!(*template_ai_task_id, 41);
    assert_eq!(*found, instance_id);
}

/// Disables the guard generator after its second death and asserts the spawn cap.
fn assert_generator_disabled_after_spawn_limit(runtime: &mut MissionFlowRuntime) {
    runtime
        .report_guard_dead(50, Some(2))
        .expect("second guard dead");
    runtime.set_symbol("external.guard", Scalar::Bool { value: false });
    runtime.step().expect("generator disabled");

    assert!(runtime.drain_object_events().is_empty());
    assert!(matches!(
        runtime.symbol("GuardGenerator_50.isSpawned"),
        Some(Scalar::Bool { value: false })
    ));
    assert!(matches!(
        runtime.symbol("GuardGenerator_50.nSpawns"),
        Some(Scalar::Int { value: 2 })
    ));
}

#[test]
fn guard_generator_spawns_respawns_and_respects_max_count() {
    let mut runtime = guard_runtime();

    runtime.step().expect("first spawn");
    assert_guard_spawn(&runtime.drain_object_events(), 1);
    assert!(matches!(
        runtime.symbol("GuardGenerator_50.nSpawns"),
        Some(Scalar::Int { value: 1 })
    ));
    assert!(matches!(
        runtime.symbol("GuardGenerator_50.isSpawned"),
        Some(Scalar::Bool { value: true })
    ));

    runtime.step().expect("duplicate tick");
    assert!(runtime.drain_object_events().is_empty());

    runtime
        .report_guard_dead(50, Some(1))
        .expect("first guard dead");
    runtime.step().expect("respawn");
    assert_guard_spawn(&runtime.drain_object_events(), 2);
    assert!(matches!(
        runtime.symbol("GuardGenerator_50.nSpawns"),
        Some(Scalar::Int { value: 2 })
    ));

    assert_generator_disabled_after_spawn_limit(&mut runtime);
}
