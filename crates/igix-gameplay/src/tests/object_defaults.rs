//! Fail-closed validation for required script-declared object-task fields.

use crate::flow::MissionFlowRuntime;
use crate::mission::{GameplayField, MissionGameplayData};
use crate::tests::fixtures::{manifest_args, recorded};
use crate::tests::gameplay_fields::{
    gameplay_bool as bool_field, gameplay_expression as expression, gameplay_float as float_field,
    gameplay_int as int_field, gameplay_position as position_field, gameplay_record as record,
    gameplay_text as text_field,
};

/// Builds the declared SCamera fields required by object-behavior validation.
pub(crate) fn scamera_task_fields() -> Vec<GameplayField> {
    vec![
        position_field("Holder Position", 0.0, 0.0, 0.0),
        float_field("Holder Gamma", 0.0),
        float_field("Camera Gamma", 0.0),
        float_field("Camera Alpha", 0.0),
        int_field("Rotate Gamma Right (d)", 0),
        int_field("Rotate Gamma Left (d)", 0),
        int_field("Rotate Gamma Speed (d/s)", 0),
        float_field("Gamma Delay (s)", 0.0),
        int_field("Viewcone Alpha (d)", 90),
        int_field("Viewcone Gamma (d)", 90),
        float_field("Viewcone length (m)", 10.0),
        text_field("Camera Model", ""),
        text_field("Camera Destroyed Model", ""),
    ]
}

/// Builds a mission-flow runtime from projected gameplay records.
fn flow_for(
    data: &igix_mission::MissionData,
    projected: MissionGameplayData,
) -> Result<MissionFlowRuntime, crate::GameplayError> {
    MissionFlowRuntime::builder()
        .data(data)
        .projected(&projected)
        .build()
}

/// Asserts SCamera creation rejects a missing viewcone length field.
fn assert_camera_requires_viewcone_length(data: &igix_mission::MissionData) {
    let mut camera_fields = scamera_task_fields();
    camera_fields.retain(|field| field.name != "Viewcone length (m)");

    let camera = MissionGameplayData {
        tasks: vec![record(30, "SCamera", camera_fields)],
    };
    let error = flow_for(data, camera).expect_err("missing camera viewcone length");
    assert!(
        error.reason().contains("Viewcone length (m)"),
        "{}",
        error.reason()
    );
}

#[test]
fn door_fields_fail_closed_when_missing() {
    let data = igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data");
    let missing_slider = MissionGameplayData {
        tasks: vec![record(2, "Door", Vec::new())],
    };
    let error = flow_for(&data, missing_slider).expect_err("missing door position slider");
    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(
        error.reason().contains("Position slider"),
        "{}",
        error.reason()
    );

    let door = MissionGameplayData {
        tasks: vec![record(2, "Door", vec![float_field("Position slider", 0.0)])],
    };
    let mut door_runtime = flow_for(&data, door).expect("door runtime creation");
    let error = door_runtime.step().expect_err("missing door open time");
    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("Open time"), "{}", error.reason());
}

#[test]
fn object_tasks_fail_closed_on_missing_required_fields() {
    let data = igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data");
    let elevator = MissionGameplayData {
        tasks: vec![record(
            20,
            "Elevator",
            vec![int_field("SplineObj taskid", -1)],
        )],
    };
    let error = flow_for(&data, elevator).expect_err("missing elevator max speed");
    assert!(error.reason().contains("Max speed"), "{}", error.reason());
    assert_camera_requires_viewcone_length(&data);

    let guard = MissionGameplayData {
        tasks: vec![record(50, "GuardGenerator", Vec::new())],
    };
    let error = flow_for(&data, guard).expect_err("missing guard max spawns");
    assert!(error.reason().contains("Max spawns"), "{}", error.reason());

    let switch = MissionGameplayData {
        tasks: vec![record(
            60,
            "Switch",
            vec![expression("On", "TRUE"), bool_field("Initial on", false)],
        )],
    };
    let error = flow_for(&data, switch).expect_err("missing switch model fields");
    assert!(error.reason().contains("On model"), "{}", error.reason());
}
