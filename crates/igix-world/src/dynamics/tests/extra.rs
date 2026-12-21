//! Additional dynamics extraction and container-descendant tests.

use super::*;

/// Builds one synthetic recorded callback with direct argument values.
fn recorded_call(name: &str, arguments: Vec<Value>) -> RecordedCall {
    RecordedCall {
        name: name.to_owned(),
        script: "test/script.qvm".to_owned(),
        pc: 4,
        arguments,
    }
}

/// Builds one `Task_New` recorded call for the conditional-container test.
fn task_new(task_id: i32, type_name: &str, trailing_unit: bool) -> RecordedCall {
    let mut arguments = vec![
        Value::Int { value: task_id },
        Value::String {
            text: type_name.to_owned(),
        },
        Value::String {
            text: String::new(),
        },
    ];

    if trailing_unit {
        arguments.push(Value::Unit);
    }

    recorded_call("Task_New", arguments)
}

#[test]
fn conditional_container_descendants_include_nested_raw_tasks() {
    let manifest = recorded_call(
        "DefineMission",
        vec![
            Value::Int { value: 1 },
            Value::String {
                text: "Mission".to_owned(),
            },
            Value::String {
                text: "Description".to_owned(),
            },
            Value::String {
                text: String::new(),
            },
            Value::Int { value: -1 },
            Value::String {
                text: "missions/location0/level1".to_owned(),
            },
            Value::String {
                text: "missions/location0/common".to_owned(),
            },
            Value::String {
                text: "missions/location0/level1".to_owned(),
            },
            Value::String {
                text: "location0".to_owned(),
            },
            Value::String {
                text: "level1".to_owned(),
            },
            Value::String {
                text: "mission1.spr".to_owned(),
            },
        ],
    );
    let calls = vec![
        manifest,
        task_new(30, "MysteryTask", false),
        task_new(11, "ConditionalContainer", true),
        task_new(10, "ConditionalContainer", true),
    ];
    let mission = igix_mission::MissionData::extract(&calls).expect("synthetic mission");
    let descendants = super::super::build::conditional_container_descendants(&mission);

    assert!(descendants.contains(&0));
    assert!(descendants.contains(&1));
    assert!(!descendants.contains(&2));
    assert_eq!(descendants.len(), 2);
}
