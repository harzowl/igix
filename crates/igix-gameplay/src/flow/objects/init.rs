//! Authored field readers and native object behavior initialization.

use igix_core::EnginePosition;
use igix_mission::{MissionData, ObjectPosition, OrientationAngles};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::state::FlowTask;
use crate::mission::{GameplayFieldValue, GameplayTaskRecord};

use super::area::AreaState;
use super::elevator::ElevatorState;
use super::guard::GuardGeneratorState;
use super::presentation::ObjectPresentation;
use super::scamera::ScameraState;
use super::state::ObjectBehavior;
use super::status::StatusMessageState;

/// Attaches the native behavior matching one object task type.
pub(in crate::flow) fn initialize_behavior(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    mission: &MissionData,
    origin_engine: EnginePosition,
) -> Result<(), GameplayError> {
    task.object.presentation = ObjectPresentation::from_record(task.type_name.as_str(), record)?;
    task.object.behavior = match task.type_name.as_str() {
        "AreaActivate" => ObjectBehavior::Area {
            state: AreaState::from_record(record, origin_engine)?,
        },
        "Elevator" => ObjectBehavior::Elevator {
            state: ElevatorState::from_record(mission, record)?,
        },
        "SCamera" => ObjectBehavior::Scamera {
            state: ScameraState::from_record(record, origin_engine)?,
        },
        "StatusMessage" => ObjectBehavior::StatusMessage {
            state: StatusMessageState::from_record(record)?,
        },
        "GuardGenerator" => ObjectBehavior::GuardGenerator {
            state: GuardGeneratorState::from_record(mission, record)?,
        },
        _ => ObjectBehavior::None,
    };

    validate_required_fields(record)?;

    Ok(())
}

/// Validates required script field presence after type-specific parsing.
fn validate_required_fields(record: &GameplayTaskRecord) -> Result<(), GameplayError> {
    let type_name = record.type_name.as_str();
    let expressions: &[&str] = match type_name {
        "AnimTask" => &["Run"],
        "Switch" => &["On"],
        "GuardGenerator" => &["Generate guards"],
        "SCamera" => &["On Expression"],
        "AlarmControl" => &[
            "On Expression",
            "Trigger Expression",
            "Alarm Expression",
            "Explosion expression",
        ],
        "ExplodeObject" => &["Explosion expression"],
        "Terminal" | "GenericTBA" | "PlaceExplosiveTBA" | "SCameraControl" => {
            &["On Expression", "Explosion expression"]
        }
        "Generator" | "Radio" => &["On expression", "Explosion expression"],
        "LevelTimer" => &["On", "Reset"],
        "LevelFlow" => &["Complete", "Failed"],
        "ConditionalContainer" => &["Condition", "Run at start", "Run at stop"],
        _ => &[],
    };

    for field in expressions {
        if field_expression(record, field).is_none() {
            return Err(missing_field(record, type_name, field));
        }
    }

    let floats: &[&str] = match type_name {
        "AlarmControl" | "ExplodeObject" | "Terminal" | "GenericTBA" | "PlaceExplosiveTBA"
        | "SCameraControl" | "Generator" | "Radio" => &["Explosion delay"],
        _ => &[],
    };

    for field in floats {
        if field_float(record, field).is_none() {
            return Err(missing_field(record, type_name, field));
        }
    }

    Ok(())
}

/// Builds one fail-closed missing-object-field error.
pub(in crate::flow) fn missing_field(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        &record.header.script_name,
        format!("{type_name} task is missing its {field} field"),
    )
}

/// Reads one projected string field, including raw text values.
pub(in crate::flow) fn field_text(record: &GameplayTaskRecord, name: &str) -> Option<String> {
    match &record.field(name)?.value {
        GameplayFieldValue::Text { value } => Some(value.clone()),
        GameplayFieldValue::Raw { value } => value.as_text().map(str::to_owned),
        _ => None,
    }
}

/// Reads one projected boolean field.
pub(in crate::flow) fn field_bool(record: &GameplayTaskRecord, name: &str) -> Option<bool> {
    match &record.field(name)?.value {
        GameplayFieldValue::Bool { value } => Some(*value),
        GameplayFieldValue::Int { value } => Some(*value != 0),
        GameplayFieldValue::Raw { value } => match value {
            crate::DataValue::Bool { value } => Some(*value),
            crate::DataValue::Int { value } => Some(*value != 0),
            _ => None,
        },
        _ => None,
    }
}

/// Reads one projected integer field, including raw integer values.
pub(in crate::flow) fn field_int(record: &GameplayTaskRecord, name: &str) -> Option<i32> {
    match &record.field(name)?.value {
        GameplayFieldValue::Int { value } => Some(*value),
        GameplayFieldValue::Float { value } if value.fract() == 0.0 => Some(*value as i32),
        GameplayFieldValue::Raw { value } => value.as_i32(),
        _ => None,
    }
}

/// Reads one projected floating-point field, including raw numeric values.
pub(in crate::flow) fn field_float(record: &GameplayTaskRecord, name: &str) -> Option<f32> {
    match &record.field(name)?.value {
        GameplayFieldValue::Float { value } => Some(*value),
        GameplayFieldValue::Int { value } => Some(*value as f32),
        GameplayFieldValue::Raw { value } => value.as_f32(),
        _ => None,
    }
}

/// Reads one projected raw world position field.
pub(in crate::flow) fn field_position(
    record: &GameplayTaskRecord,
    name: &str,
) -> Option<ObjectPosition> {
    match &record.field(name)?.value {
        GameplayFieldValue::Position { value } => Some(*value),
        _ => None,
    }
}

/// Reads one projected orientation angle field.
pub(in crate::flow) fn field_orientation(
    record: &GameplayTaskRecord,
    name: &str,
) -> Option<OrientationAngles> {
    match &record.field(name)?.value {
        GameplayFieldValue::Orientation { value } => Some(*value),
        _ => None,
    }
}

/// Reads one projected expression-source field verbatim.
pub(in crate::flow) fn field_expression(record: &GameplayTaskRecord, name: &str) -> Option<String> {
    match &record.field(name)?.value {
        GameplayFieldValue::Expression { source } => Some(source.clone()),
        _ => None,
    }
}

/// Reads one projected three-number tuple field.
pub(in crate::flow) fn field_triple(
    record: &GameplayTaskRecord,
    name: &str,
) -> Option<(f32, f32, f32)> {
    match &record.field(name)?.value {
        GameplayFieldValue::Triple {
            first,
            second,
            third,
        } => Some((*first, *second, *third)),
        _ => None,
    }
}
