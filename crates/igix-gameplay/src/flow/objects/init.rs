//! Authored field readers and native object behavior initialization.

use igix_core::EnginePosition;
use igix_mission::{MissionData, ObjectPosition, OrientationAngles, TaskType};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::state::FlowTask;
use crate::mission::{GameplayFieldValue, GameplayTaskRecord};

use super::anim::AnimTaskState;
use super::area::AreaState;
use super::audio::ConditionalSoundState;
use super::door::DoorState;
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
    let task_type = TaskType::from_name(&task.type_name);
    task.object.presentation = ObjectPresentation::from_record(task_type, record)?;
    task.object.behavior = match task_type {
        Some(TaskType::AnimTask) => ObjectBehavior::AnimTask {
            state: AnimTaskState::from_record(record)?,
        },
        Some(TaskType::ConditionalSound) => ObjectBehavior::ConditionalSound {
            state: ConditionalSoundState::from_record(record, origin_engine)?,
        },
        Some(TaskType::Door) => match DoorState::from_mission(mission, record, origin_engine) {
            Some(state) => ObjectBehavior::Door { state },
            None => ObjectBehavior::None,
        },
        Some(TaskType::AreaActivate) => ObjectBehavior::Area {
            state: AreaState::from_record(record, origin_engine)?,
        },
        Some(TaskType::Elevator) => ObjectBehavior::Elevator {
            state: ElevatorState::from_record(mission, record)?,
        },
        Some(TaskType::SecurityCamera) => ObjectBehavior::Scamera {
            state: ScameraState::from_record(record, origin_engine)?,
        },
        Some(TaskType::StatusMessage) => ObjectBehavior::StatusMessage {
            state: StatusMessageState::from_record(record)?,
        },
        Some(TaskType::GuardGenerator) => ObjectBehavior::GuardGenerator {
            state: GuardGeneratorState::from_record(mission, record)?,
        },
        _ => ObjectBehavior::None,
    };

    validate_required_fields(record, task_type)?;

    Ok(())
}

/// Validates required script field presence after type-specific parsing.
fn validate_required_fields(
    record: &GameplayTaskRecord,
    task_type: Option<TaskType>,
) -> Result<(), GameplayError> {
    let type_name = record.type_name.as_str();

    for field in required_expressions(task_type) {
        if field_expression(record, field).is_none() {
            return Err(missing_field(record, type_name, field));
        }
    }

    for field in required_floats(task_type) {
        if field_float(record, field).is_none() {
            return Err(missing_field(record, type_name, field));
        }
    }

    Ok(())
}

/// Returns expression fields every task of one type must declare.
fn required_expressions(task_type: Option<TaskType>) -> &'static [&'static str] {
    match task_type {
        Some(TaskType::AnimTask) => &["Run"],
        Some(TaskType::Switch) => &["On"],
        Some(TaskType::GuardGenerator) => &["Generate guards"],
        Some(TaskType::SecurityCamera) => &["On Expression"],
        Some(TaskType::AlarmControl) => &[
            "On Expression",
            "Trigger Expression",
            "Alarm Expression",
            "Explosion expression",
        ],
        Some(TaskType::ExplodeObject) => &["Explosion expression"],
        Some(
            TaskType::Terminal
            | TaskType::GenericTba
            | TaskType::PlaceExplosiveTba
            | TaskType::SecurityCameraControl,
        ) => &["On Expression", "Explosion expression"],
        Some(TaskType::Generator | TaskType::Radio) => &["On expression", "Explosion expression"],
        Some(TaskType::LevelTimer) => &["On", "Reset"],
        Some(TaskType::LevelFlow) => &["Complete", "Failed"],
        Some(TaskType::ConditionalContainer) => &["Condition", "Run at start", "Run at stop"],
        Some(TaskType::ConditionalSound) => &["Condition"],
        Some(TaskType::AiStationaryGunHolder) => &["On expression"],
        Some(TaskType::BinocularOverlayHolder) => &["Visible expression"],
        _ => &[],
    }
}

/// Returns floating-point fields every task of one type must declare.
fn required_floats(task_type: Option<TaskType>) -> &'static [&'static str] {
    match task_type {
        Some(
            TaskType::AlarmControl
            | TaskType::ExplodeObject
            | TaskType::Terminal
            | TaskType::GenericTba
            | TaskType::PlaceExplosiveTba
            | TaskType::SecurityCameraControl
            | TaskType::Generator
            | TaskType::Radio,
        ) => &["Explosion delay"],
        _ => &[],
    }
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
