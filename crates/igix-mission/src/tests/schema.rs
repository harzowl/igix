//! Generated task schema, metadata and registry tests.

use std::collections::HashSet;

use igix_qvm::{RecordedCall, Value};

use crate::{FieldType, MissionData, MissionErrorKind, StaticModelKind, TaskType, task_fields};

use super::{float, ident, int, manifest_call, string, task_call};

/// Builds one `Task_DeclareParameters` call from owner metadata.
pub(super) fn declaration_for(
    task_type: TaskType,
    fields: &[crate::TaskFieldSpec],
) -> RecordedCall {
    let mut arguments = vec![string(task_type.as_str())];

    for field in fields {
        arguments.push(string(field.name));
        arguments.push(string(field.field_type.as_str()));
    }

    RecordedCall {
        script: "test/script.qvm".to_owned(),
        pc: 4,
        name: "Task_DeclareParameters".to_owned(),
        arguments,
    }
}

/// Builds one valid flattened value for a field type.
fn field_value(field_type: FieldType) -> Vec<Value> {
    match field_type {
        FieldType::ObjectPos
        | FieldType::Rgb
        | FieldType::RealSingleTriple
        | FieldType::RealSingleNineAxis
        | FieldType::RealDoubleTriple => {
            vec![float(0.0), float(0.0), float(0.0)]
        }
        FieldType::VarString => vec![string("TRUE")],
        FieldType::BoolByte => vec![ident("FALSE")],
        FieldType::PushButton => vec![ident("TRUE")],
        FieldType::DropDownCombo => vec![string("TRUE")],
        FieldType::IntHalfword | FieldType::IntWord => vec![int(0)],
        FieldType::RealSingle
        | FieldType::RealDouble
        | FieldType::Angle
        | FieldType::Degrees
        | FieldType::Real
        | FieldType::Float => vec![float(0.0)],
        FieldType::StringShort
        | FieldType::StringMedium
        | FieldType::StringLong
        | FieldType::MediumStringEnum => vec![string("")],
    }
}

/// Builds all flattened values matching one schema.
fn field_values(fields: &[crate::TaskFieldSpec]) -> Vec<Value> {
    fields
        .iter()
        .flat_map(|field| field_value(field.field_type))
        .collect()
}

#[test]
fn field_type_metadata_round_trips_and_reports_widths() {
    let mut unique = HashSet::new();

    for &field_type in FieldType::ALL {
        assert!(unique.insert(field_type.as_str()));
        assert_eq!(FieldType::from_name(field_type.as_str()), Some(field_type));
        assert_eq!(field_type.to_string(), field_type.as_str());
    }

    assert_eq!(FieldType::ALL.len(), FieldType::NAMES.len());
    assert_eq!(FieldType::ObjectPos.width(), 3);
    assert_eq!(FieldType::Rgb.width(), 3);
    assert_eq!(FieldType::RealSingleNineAxis.width(), 3);
    assert_eq!(FieldType::RealDoubleTriple.width(), 3);
    assert_eq!(FieldType::StringMedium.width(), 1);
    assert_eq!(FieldType::from_name("NotAFieldType"), None);
}

#[test]
fn task_type_metadata_round_trips_family_and_placement() {
    let mut unique = HashSet::new();

    for &task_type in TaskType::ALL {
        assert!(unique.insert(task_type.as_str()));
        assert_eq!(TaskType::from_name(task_type.as_str()), Some(task_type));
        assert_eq!(task_type.to_string(), task_type.as_str());
    }

    assert_eq!(TaskType::ALL.len(), TaskType::NAMES.len());
    assert_eq!(TaskType::from_name("UnknownTaskType"), None);
    assert_eq!(TaskType::FlatSky.family(), crate::TaskFamily::Environment);
    assert_eq!(
        TaskType::TextureModifier.family(),
        crate::TaskFamily::Terrain
    );
    assert_eq!(TaskType::HumanPlayer.family(), crate::TaskFamily::Player);
    assert_eq!(TaskType::Generator.family(), crate::TaskFamily::Object);
    assert_eq!(
        TaskType::Generator.placement(),
        Some(crate::TaskPlacement::Generator)
    );
    assert_eq!(
        StaticModelKind::Generator.placement(),
        crate::TaskPlacement::Generator
    );
    assert_eq!(
        TaskType::Generator.placement(),
        Some(StaticModelKind::Generator.placement())
    );
}

#[test]
fn every_registered_task_type_validates_and_extracts() {
    let mut count = 0_usize;

    for &task_type in TaskType::ALL {
        let Some(fields) = task_fields(task_type) else {
            continue;
        };
        let calls = vec![
            manifest_call(),
            declaration_for(task_type, fields),
            task_call(task_type.as_str(), 0, field_values(fields)),
        ];
        let data = MissionData::extract(&calls)
            .unwrap_or_else(|error| panic!("{} failed: {error}", task_type.as_str()));

        assert_eq!(
            data.world_state.raw_tasks.len(),
            1,
            "{}",
            task_type.as_str()
        );
        assert_eq!(data.world_state.raw_tasks[0].type_name, task_type.as_str());
        assert!(data.summary_state.unknown_task_types.is_empty());
        assert!(data.summary_state.unknown_declaration_types.is_empty());
        count += 1;
    }

    assert!(count >= 35, "only {count} task schemas registered");
}

#[test]
fn schema_drift_rejects_wrong_fields_missing_extra_and_order() {
    let fields = task_fields(TaskType::Fence).expect("Fence schema");
    let base_values = field_values(fields);
    let manifest = manifest_call();

    let cases = [
        vec![("Position", "ObjectPos")],
        vec![
            ("Position", "ObjectPos"),
            ("Gamma", "Real32"),
            ("Model", "String16"),
            ("Extra", "Int32"),
        ],
        vec![
            ("Gamma", "Real32"),
            ("Position", "ObjectPos"),
            ("Model", "String16"),
        ],
        vec![
            ("Position", "ObjectPos"),
            ("Gamma", "Int32"),
            ("Model", "String16"),
        ],
    ];

    for case in cases {
        let mut declaration = RecordedCall {
            script: "test/script.qvm".to_owned(),
            pc: 4,
            name: "Task_DeclareParameters".to_owned(),
            arguments: vec![string("Fence")],
        };

        for (name, field_type) in case {
            declaration.arguments.push(string(name));
            declaration.arguments.push(string(field_type));
        }

        let calls = vec![
            manifest.clone(),
            declaration,
            task_call("Fence", 1, base_values.clone()),
        ];
        let error = MissionData::extract(&calls).expect_err("schema drift");

        assert_eq!(error.kind(), MissionErrorKind::SchemaDrift);
    }
}

#[test]
fn short_or_malformed_static_tasks_report_field_diagnostics() {
    let manifest = manifest_call();

    let short = task_call("Fence", 1, vec![float(0.0), float(0.0), float(0.0)]);
    let error = MissionData::extract(&[manifest.clone(), short]).expect_err("short fence");

    assert_eq!(error.kind(), MissionErrorKind::MalformedCallback);
    assert!(error.reason().contains("Gamma"), "{}", error.reason());

    let bad = task_call(
        "Fence",
        1,
        vec![
            float(0.0),
            float(0.0),
            float(0.0),
            float(0.0),
            ident("not-a-string"),
            string(""),
        ],
    );
    let error = MissionData::extract(&[manifest, bad]).expect_err("bad fence model");

    assert_eq!(error.kind(), MissionErrorKind::InvalidValue);
    assert!(error.reason().contains("Model"), "{}", error.reason());
}

#[test]
fn unknown_task_and_declaration_types_stay_observable() {
    let mut declaration = RecordedCall {
        script: "test/script.qvm".to_owned(),
        pc: 9,
        name: "Task_DeclareParameters".to_owned(),
        arguments: vec![string("MysteryTask"), string("Value"), string("Int32")],
    };
    let unknown = RecordedCall {
        script: "test/script.qvm".to_owned(),
        pc: 17,
        name: "Task_New".to_owned(),
        arguments: vec![int(7), string("MysteryTask"), string("mystery"), int(4)],
    };
    declaration.pc = 9;

    let data = MissionData::extract(&[manifest_call(), declaration, unknown]).expect("extract");

    assert_eq!(data.summary_state.unknown_task_types, ["MysteryTask"]);
    assert_eq!(
        data.summary_state.unknown_declaration_types,
        ["MysteryTask"]
    );
    assert_eq!(data.world_state.raw_tasks[0].type_name, "MysteryTask");
    assert_eq!(data.world_state.raw_tasks[0].script, "test/script.qvm");
    assert_eq!(data.world_state.raw_tasks[0].pc, 17);
}
