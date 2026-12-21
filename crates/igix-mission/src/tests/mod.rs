//! Mission extraction and schema failure tests.

use igix_qvm::{RecordedCall, Value};

use crate::{MissionData, MissionError};

mod ai_graph;
mod effects;
mod environment;
mod extraction;
mod extraction_environment;
mod failures;
mod loader;
mod motion;
mod schema;
mod static_model_motion;
mod static_objects;
mod weapons;

fn int(value: i32) -> Value {
    Value::Int { value }
}

fn float(value: f32) -> Value {
    Value::Float { value }
}

fn string(text: &str) -> Value {
    Value::String {
        text: text.to_owned(),
    }
}

fn ident(name: &str) -> Value {
    Value::Identifier {
        name: name.to_owned(),
    }
}

fn unit() -> Value {
    Value::Unit
}

fn call(name: &str, arguments: Vec<Value>) -> RecordedCall {
    RecordedCall {
        script: "test/script.qvm".to_owned(),
        pc: 4,
        name: name.to_owned(),
        arguments,
    }
}

fn manifest_call() -> RecordedCall {
    call(
        "DefineMission",
        vec![
            int(1),
            string("Mission 1 Name"),
            string("Mission 1 Desc"),
            string(""),
            int(2),
            string("missions/location0/level1"),
            string("missions/location0/common"),
            string("missions/location0/level1"),
            string("location0"),
            string("level1"),
            string("mission1.spr"),
        ],
    )
}

fn task_call(type_name: &str, task_id: i32, fields: Vec<Value>) -> RecordedCall {
    let mut arguments = vec![int(task_id), string(type_name), string("instance")];

    arguments.extend(fields);

    call("Task_New", arguments)
}

fn declaration_call(fields: &[(&str, &str)]) -> RecordedCall {
    let mut arguments = vec![string("Building")];

    for (name, type_name) in fields {
        arguments.push(string(name));
        arguments.push(string(type_name));
    }

    call("Task_DeclareParameters", arguments)
}

fn valid_building_fields() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Position", "ObjectPos"),
        ("Orientation", "Real32x9"),
        ("Model", "String16"),
    ]
}

fn tile_map_call(tile_set: i32) -> RecordedCall {
    let mut fields = vec![int(tile_set)];

    fields.extend((0..64).map(|index| int(index % 18)));

    call("CreateTerrainTileMap", fields)
}

fn material_call(material: i32) -> RecordedCall {
    let mut fields = vec![int(material), int(1)];

    for _ in 0..32 {
        fields.extend([
            ident("TRUE"),
            int(2),
            int(0),
            int(2),
            int(0),
            int(2),
            int(0),
        ]);
    }

    call("CreateTerrainMaterial", fields)
}

pub(crate) fn tests_explode_call() -> RecordedCall {
    static_objects::explode_call()
}

fn extract_with(extra: Vec<RecordedCall>) -> Result<MissionData, MissionError> {
    let mut calls = vec![manifest_call()];

    calls.extend(extra);

    MissionData::extract(&calls)
}

fn expect_kind(calls: &[RecordedCall], expected: crate::MissionErrorKind) {
    match MissionData::extract(calls) {
        Ok(_) => panic!("expected mission error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}
