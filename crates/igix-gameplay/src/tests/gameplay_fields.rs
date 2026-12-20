//! Projected gameplay task and field builders for runtime tests.

/// Builds one projected gameplay field for native runtime tests.
pub(crate) fn gameplay_field(
    name: &str,
    type_name: &str,
    value: crate::mission::GameplayFieldValue,
) -> crate::mission::GameplayField {
    crate::mission::GameplayField {
        name: name.to_owned(),
        type_name: type_name.to_owned(),
        raw_values: Vec::new(),
        value,
    }
}

/// Builds one projected expression field.
pub(crate) fn gameplay_expression(name: &str, source: &str) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "VarString",
        crate::mission::GameplayFieldValue::Expression {
            source: source.to_owned(),
        },
    )
}

/// Builds one projected boolean field.
pub(crate) fn gameplay_bool(name: &str, value: bool) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "bool8",
        crate::mission::GameplayFieldValue::Bool { value },
    )
}

/// Builds one projected integer field.
pub(crate) fn gameplay_int(name: &str, value: i32) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "Int32",
        crate::mission::GameplayFieldValue::Int { value },
    )
}

/// Builds one projected floating-point field.
pub(crate) fn gameplay_float(name: &str, value: f32) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "Real32",
        crate::mission::GameplayFieldValue::Float { value },
    )
}

/// Builds one projected fixed-text field.
pub(crate) fn gameplay_text(name: &str, value: &str) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "String16",
        crate::mission::GameplayFieldValue::Text {
            value: value.to_owned(),
        },
    )
}

/// Builds one projected world-position field.
pub(crate) fn gameplay_position(
    name: &str,
    x: f32,
    y: f32,
    z: f32,
) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "ObjectPos",
        crate::mission::GameplayFieldValue::Position {
            value: igix_mission::ObjectPosition { x, y, z },
        },
    )
}

/// Builds one projected orientation field initialized to zero angles.
pub(crate) fn gameplay_orientation(name: &str) -> crate::mission::GameplayField {
    gameplay_field(
        name,
        "Real32x9",
        crate::mission::GameplayFieldValue::Orientation {
            value: igix_mission::OrientationAngles {
                first: 0.0,
                second: 0.0,
                third: 0.0,
            },
        },
    )
}

/// Builds one projected indexed task record for runtime tests.
pub(crate) fn indexed_gameplay_record(
    raw_task_index: usize,
    task_id: i32,
    type_name: &str,
    fields: Vec<crate::mission::GameplayField>,
) -> crate::mission::GameplayTaskRecord {
    crate::mission::GameplayTaskRecord {
        header: igix_mission::TaskHeader {
            raw_task_index,
            task_id,
            script_name: String::new(),
        },
        type_name: type_name.to_owned(),
        script_name: String::new(),
        family: crate::mission::GameplayTaskFamily::Other,
        fields,
        trailing: Vec::new(),
    }
}

/// Builds one projected first-task record for runtime tests.
pub(crate) fn gameplay_record(
    task_id: i32,
    type_name: &str,
    fields: Vec<crate::mission::GameplayField>,
) -> crate::mission::GameplayTaskRecord {
    indexed_gameplay_record(0, task_id, type_name, fields)
}
