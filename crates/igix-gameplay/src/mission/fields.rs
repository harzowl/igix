//! Declared mission field width and typed value conversion.

use igix_mission::{ColorRgb, FieldType, ObjectPosition, OrientationAngles};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::DataValue;

use super::types::{GameplayField, GameplayFieldValue};

/// Returns how many flattened values one declared type consumes.
pub(crate) fn field_width(type_name: &str) -> usize {
    igix_mission::declared_type_width(type_name)
}

impl GameplayField {
    /// Projects one declared field and validates its flattened values.
    pub(crate) fn project(
        name: &str,
        type_name: &str,
        raw: &[igix_qvm::Value],
        script: &str,
        pc: usize,
    ) -> Result<Self, GameplayError> {
        let raw_values: Vec<DataValue> = raw.iter().map(DataValue::from_qvm).collect();
        let value = convert_field(type_name, &raw_values, name, script, pc)?;

        Ok(Self {
            name: name.to_owned(),
            type_name: type_name.to_owned(),
            raw_values,
            value,
        })
    }
}

/// Converts already validated raw values according to a declared type name.
fn convert_field(
    type_name: &str,
    values: &[DataValue],
    field: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    let context = format!("{field} ({type_name})");

    match FieldType::from_name(type_name) {
        Some(FieldType::ObjectPos) => convert_position(values, &context, script, pc),
        Some(FieldType::Rgb) => convert_color(values, &context, script, pc),
        Some(FieldType::RealSingleNineAxis) => convert_orientation(values, &context, script, pc),
        Some(FieldType::RealSingleTriple | FieldType::RealDoubleTriple) => {
            convert_triple(values, &context, script, pc)
        }
        Some(FieldType::VarString) => convert_expression(values.first(), &context, script, pc),
        Some(FieldType::BoolByte) => convert_bool(values.first(), &context, script, pc),
        Some(FieldType::IntHalfword | FieldType::IntWord) => {
            convert_int(values.first(), &context, script, pc)
        }
        Some(
            FieldType::RealSingle
            | FieldType::RealDouble
            | FieldType::Angle
            | FieldType::Degrees
            | FieldType::Real
            | FieldType::Float,
        ) => convert_float(values.first(), &context, script, pc),
        Some(
            FieldType::StringShort
            | FieldType::StringMedium
            | FieldType::StringLong
            | FieldType::MediumStringEnum,
        ) => convert_text(values.first(), &context, script, pc),
        Some(FieldType::PushButton | FieldType::DropDownCombo) | None => {
            Ok(GameplayFieldValue::Raw {
                value: clone_raw(values, &context, script, pc)?,
            })
        }
    }
}

/// Converts a three-value `ObjectPos` field.
fn convert_position(
    values: &[DataValue],
    context: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    Ok(GameplayFieldValue::Position {
        value: ObjectPosition {
            x: number_at(values, 0, context, script, pc)?,
            y: number_at(values, 1, context, script, pc)?,
            z: number_at(values, 2, context, script, pc)?,
        },
    })
}

/// Converts a three-value `RGB` field.
fn convert_color(
    values: &[DataValue],
    context: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    Ok(GameplayFieldValue::Color {
        value: ColorRgb {
            red: number_at(values, 0, context, script, pc)?,
            green: number_at(values, 1, context, script, pc)?,
            blue: number_at(values, 2, context, script, pc)?,
        },
    })
}

/// Converts a three-angle orientation field into raw angle triples.
fn convert_orientation(
    values: &[DataValue],
    context: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    Ok(GameplayFieldValue::Orientation {
        value: OrientationAngles {
            first: number_at(values, 0, context, script, pc)?,
            second: number_at(values, 1, context, script, pc)?,
            third: number_at(values, 2, context, script, pc)?,
        },
    })
}

/// Converts a generic three-number tuple field.
fn convert_triple(
    values: &[DataValue],
    context: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    let first = number_at(values, 0, context, script, pc)?;
    let second = number_at(values, 1, context, script, pc)?;
    let third = number_at(values, 2, context, script, pc)?;

    Ok(GameplayFieldValue::Triple {
        first,
        second,
        third,
    })
}

/// Converts an expression-source string field.
fn convert_expression(
    value: Option<&DataValue>,
    context: &str,
    script: &str,
    pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    match value {
        Some(DataValue::Text { value }) => Ok(GameplayFieldValue::Expression {
            source: value.clone(),
        }),
        Some(other) => Err(GameplayError::invalid_value(
            script,
            pc,
            context,
            "expression string",
            other,
        )),
        None => Err(missing_field(script, pc, context)),
    }
}

/// Converts a declared boolean field from a TRUE/FALSE symbol or 0/1 integer.
fn convert_bool(
    flag_raw: Option<&DataValue>,
    flag_label: &str,
    flag_source: &str,
    flag_pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    match flag_raw {
        Some(DataValue::Bool { value }) => Ok(GameplayFieldValue::Bool { value: *value }),
        Some(DataValue::Int { value }) => Ok(GameplayFieldValue::Bool { value: *value != 0 }),
        Some(DataValue::Float { value }) if value.is_finite() => Ok(GameplayFieldValue::Bool {
            value: *value != 0.0,
        }),
        Some(other) => Err(GameplayError::invalid_value(
            flag_source,
            flag_pc,
            flag_label,
            "boolean",
            other,
        )),
        None => Err(missing_field(flag_source, flag_pc, flag_label)),
    }
}

/// Converts an integer or symbol-constant field.
fn convert_int(
    int_raw: Option<&DataValue>,
    int_label: &str,
    int_source: &str,
    int_pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    match int_raw {
        Some(DataValue::Int { value }) => Ok(GameplayFieldValue::Int { value: *value }),
        Some(DataValue::Symbol { name }) => Ok(GameplayFieldValue::Symbol { name: name.clone() }),
        Some(other) => Err(GameplayError::invalid_value(
            int_source,
            int_pc,
            int_label,
            "int or symbol",
            other,
        )),
        None => Err(missing_field(int_source, int_pc, int_label)),
    }
}

/// Converts a real or symbol-constant field.
fn convert_float(
    number_raw: Option<&DataValue>,
    number_label: &str,
    number_source: &str,
    number_pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    match number_raw {
        Some(DataValue::Symbol { name }) => Ok(GameplayFieldValue::Symbol { name: name.clone() }),
        Some(other) => other
            .as_f32()
            .map(|value| GameplayFieldValue::Float { value })
            .ok_or_else(|| {
                GameplayError::invalid_value(
                    number_source,
                    number_pc,
                    number_label,
                    "number or symbol",
                    other,
                )
            }),
        None => Err(missing_field(number_source, number_pc, number_label)),
    }
}

/// Converts one fixed-string field into preserved text.
fn convert_text(
    text_raw: Option<&DataValue>,
    text_label: &str,
    text_source: &str,
    text_pc: usize,
) -> Result<GameplayFieldValue, GameplayError> {
    match text_raw {
        Some(DataValue::Text { value }) => Ok(GameplayFieldValue::Text {
            value: value.clone(),
        }),
        Some(other) => Err(GameplayError::invalid_value(
            text_source,
            text_pc,
            text_label,
            "string",
            other,
        )),
        None => Err(missing_field(text_source, text_pc, text_label)),
    }
}

/// Clones one raw value preserving its original variant.
fn clone_raw(
    values: &[DataValue],
    context: &str,
    script: &str,
    pc: usize,
) -> Result<DataValue, GameplayError> {
    values
        .first()
        .cloned()
        .ok_or_else(|| missing_field(script, pc, context))
}

/// Reads one numeric element from a compound field.
fn number_at(
    values: &[DataValue],
    index: usize,
    context: &str,
    script: &str,
    pc: usize,
) -> Result<f32, GameplayError> {
    let value = values
        .get(index)
        .ok_or_else(|| missing_field(script, pc, context))?;

    value
        .as_f32()
        .ok_or_else(|| GameplayError::invalid_value(script, pc, context, "finite number", value))
}

/// Builds one missing-field error.
fn missing_field(script: &str, pc: usize, context: &str) -> GameplayError {
    GameplayError::at(
        GameplayErrorKind::MalformedCallback,
        script,
        pc,
        format!("{context}: declared field has no value"),
    )
}
