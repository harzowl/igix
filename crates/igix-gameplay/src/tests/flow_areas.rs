//! Loaded `AreaActivate` geometry, rotation and criteria tests.

use igix_qvm::RecordedCall;
use igix_task::Scalar;

use crate::flow::{AreaHuman, MissionFlowRuntime};
use crate::mission::MissionGameplayData;
use crate::player::WorldVector;
use crate::tests::fixtures::{float, int, manifest_args, recorded, text};
use crate::tests::flow_support::{flow_declaration, flow_task_record};

fn area_flow_calls(criteria: &str) -> Vec<RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        flow_declaration(
            "AreaActivate",
            &[
                ("Position", "ObjectPos"),
                ("Orientation", "Real32x9"),
                ("Dimensions", "Real32x3"),
                ("Criteria", "VarString"),
            ],
        ),
        flow_task_record(
            1,
            "AreaActivate",
            "AreaActivate_1",
            &[
                int(4096),
                int(0),
                int(0),
                int(0),
                int(0),
                int(0),
                int(8192),
                int(8192),
                int(8192),
                text(criteria),
            ],
        ),
        flow_task_record(
            2,
            "AreaActivate",
            "AreaActivate_2",
            &[
                int(0),
                int(0),
                int(0),
                int(0),
                int(0),
                float(std::f32::consts::FRAC_PI_2),
                int(16384),
                int(4096),
                int(4096),
                text("CRITERIA_HUMAN1 | CRITERIA_VEHICLE"),
            ],
        ),
    ]
}

#[test]
fn flow_areas_use_loaded_geometry_rotation_and_criteria() {
    let calls = area_flow_calls("CRITERIA_HUMAN0");
    let data = igix_mission::MissionData::extract(&calls).expect("mission data");
    let projected = MissionGameplayData::project(&data).expect("projected");
    let mut runtime = MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
        .expect("runtime");
    let humans = [
        AreaHuman {
            position: WorldVector::horizontal(1.0, 0.0),
            team: 0,
        },
        AreaHuman {
            position: WorldVector::horizontal(0.0, -1.5),
            team: 1,
        },
    ];
    let vehicles = [
        WorldVector::horizontal(0.0, -1.0),
        WorldVector::horizontal(0.8, 0.0),
    ];

    runtime.set_area_occupants(&humans, &vehicles);
    runtime.step().expect("step");

    assert_eq!(
        runtime.symbol("AreaActivate_1.nActive"),
        Some(Scalar::Int { value: 1 })
    );
    assert_eq!(
        runtime.symbol("AreaActivate_2.nActive"),
        Some(Scalar::Int { value: 2 })
    );

    runtime.set_area_occupants(&[], &[]);
    runtime.step().expect("step empty");

    assert_eq!(
        runtime.symbol("AreaActivate_1.nActive"),
        Some(Scalar::Int { value: 0 })
    );
    assert_eq!(
        runtime.symbol("AreaActivate_2.nActive"),
        Some(Scalar::Int { value: 0 })
    );
}

#[test]
fn flow_areas_fail_closed_on_unknown_criteria() {
    let calls = area_flow_calls("CRITERIA_UNKNOWN");
    let data = igix_mission::MissionData::extract(&calls).expect("mission data");
    let projected = MissionGameplayData::project(&data).expect("projected");

    assert!(
        MissionFlowRuntime::builder()
            .data(&data)
            .projected(&projected)
            .build()
            .is_err()
    );
}
