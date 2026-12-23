//! Authored field readers and native object behavior initialization.

use igix_core::EnginePosition;
use igix_mission::{MissionData, ObjectPosition, OrientationAngles, TaskType};

use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::state::FlowTask;
use crate::mission::{GameplayFieldValue, GameplayTaskRecord};

use super::anim::AnimTaskState;
use super::area::AreaState;
use super::audio::ConditionalSoundState;
use super::door::DoorState;
use super::effects::{MineFieldState, RainState, SmokeState, explosion_spec_from_record};
use super::elevator::ElevatorState;
use super::guard::GuardGeneratorState;
use super::presentation::ObjectPresentation;
use super::scamera::ScameraState;
use super::state::ObjectBehavior;
use super::status::StatusMessageState;

impl FlowTask {
    /// Attaches the native behavior matching one object task type.
    pub(in crate::flow) fn initialize_behavior(
        &mut self,
        record: &GameplayTaskRecord,
        mission: &MissionData,
        origin_engine: EnginePosition,
    ) -> Result<(), GameplayError> {
        let task_type = TaskType::from_name(&self.task_state.type_name);
        self.object.presentation = ObjectPresentation::from_record(task_type, record)?;
        self.object.object_core.authored_position = field_position(record, "Position")
            .map(|position| position.object_to_local(origin_engine));
        self.object.object_core.authored_orientation = field_orientation(record, "Orientation");

        let behavior = build_behavior(self, task_type, record, mission, origin_engine)?;
        self.object.behavior = behavior;

        if task_type == Some(TaskType::Door) {
            let slider = field_float(record, "Position slider")
                .ok_or_else(|| GameplayError::missing_field(record, "Door", "Position slider"))?;

            if !slider.is_finite() || !(0.0..=1.0).contains(&slider) {
                return Err(GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &record.header.script_name,
                    format!("Door Position slider must be within 0..=1, found {slider}"),
                ));
            }

            self.object.object_door.door_progress = slider;
        }

        if self.object.object_explosion.explosion_spec.is_none() && has_explodable_fields(task_type)
        {
            self.object.object_explosion.explosion_spec = Some(explosion_spec_from_record(record)?);
        }

        initialize_tba_activation(self, record, task_type)?;
        validate_required_fields(record, task_type)?;

        Ok(())
    }
}

/// Loads and validates authored TBA activation, icon and placement fields.
fn initialize_tba_activation(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    task_type: Option<TaskType>,
) -> Result<(), GameplayError> {
    let Some(kind) =
        task_type.filter(|kind| matches!(kind, TaskType::GenericTba | TaskType::PlaceExplosiveTba))
    else {
        return Ok(());
    };
    let type_name = if kind == TaskType::PlaceExplosiveTba {
        "PlaceExplosiveTBA"
    } else {
        "GenericTBA"
    };
    let animation = field_int(record, "Activate Anim")
        .ok_or_else(|| GameplayError::missing_field(record, type_name, "Activate Anim"))?;

    if !(-32_768..=32_767).contains(&animation) {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!("{type_name} Activate Anim must fit int16, found {animation}"),
        ));
    }

    let status_icon = field_text(record, "Click to select sprite")
        .ok_or_else(|| GameplayError::missing_field(record, type_name, "Click to select sprite"))?;

    task.object.object_tba.activate_animation_id = animation;
    task.object.object_tba.status_icon = status_icon;

    if kind == TaskType::PlaceExplosiveTba {
        initialize_place_explosive_fields(task, record, type_name)?;
    }

    Ok(())
}

/// Loads and validates PlaceExplosiveTBA activation radius and target task id.
fn initialize_place_explosive_fields(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    type_name: &str,
) -> Result<(), GameplayError> {
    let radius = field_float(record, "Activate radius (meters)").ok_or_else(|| {
        GameplayError::missing_field(record, type_name, "Activate radius (meters)")
    })?;

    if !radius.is_finite() || radius < 0.0 {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!(
                "{type_name} Activate radius (meters) must be finite and non-negative, found {radius}"
            ),
        ));
    }

    let target = field_int(record, "Task ID to place")
        .ok_or_else(|| GameplayError::missing_field(record, type_name, "Task ID to place"))?;

    if target < -1 {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!("{type_name} Task ID to place must be -1 or a task id, found {target}"),
        ));
    }

    task.object.object_tba.activate_radius_metres = Some(radius);
    task.object.object_tba.task_id_to_place = Some(target);

    Ok(())
}

/// Builds one typed object behavior for a loaded task family.
fn build_behavior(
    task: &mut FlowTask,
    task_type: Option<TaskType>,
    record: &GameplayTaskRecord,
    mission: &MissionData,
    origin_engine: EnginePosition,
) -> Result<ObjectBehavior, GameplayError> {
    let behavior = match task_type {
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
        Some(TaskType::Smoke) => build_smoke_behavior(task, record, origin_engine)?,
        Some(TaskType::RainEffect) => ObjectBehavior::Rain {
            state: RainState::from_record(record)?,
        },
        Some(TaskType::MineField) => build_mine_field_behavior(task, record, origin_engine)?,
        Some(
            TaskType::Fence
            | TaskType::ComputerHilight
            | TaskType::HumanPlayerInput
            | TaskType::AmbientArea,
        ) => build_auxiliary_behavior(task_type, record, origin_engine)?,
        _ => ObjectBehavior::None,
    };

    Ok(behavior)
}

/// Builds fence, computer-highlight and player-input metadata behaviors.
fn build_auxiliary_behavior(
    task_type: Option<TaskType>,
    record: &GameplayTaskRecord,
    origin_engine: EnginePosition,
) -> Result<ObjectBehavior, GameplayError> {
    let behavior = match task_type {
        Some(TaskType::Fence) => ObjectBehavior::Fence {
            state: super::state::FenceState::default(),
        },
        Some(TaskType::ComputerHilight) => ObjectBehavior::ComputerHilight {
            state: super::computer::ComputerHilightState::from_record(record, origin_engine)?,
        },
        Some(TaskType::HumanPlayerInput) => ObjectBehavior::HumanPlayerInput {
            state: super::input::HumanPlayerInputState::from_record(record)?,
        },
        Some(TaskType::AmbientArea) => ObjectBehavior::AmbientArea {
            state: super::ambient::AmbientAreaState::from_record(record, origin_engine)?,
        },
        _ => ObjectBehavior::None,
    };

    Ok(behavior)
}

/// Builds a smoke behavior and seeds its authored generate factor.
fn build_smoke_behavior(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    origin_engine: EnginePosition,
) -> Result<ObjectBehavior, GameplayError> {
    let state = SmokeState::from_record(record, origin_engine)?;

    task.set_real(
        "vGenerateFactor",
        f64::from(state.config.smoke_core.initial_generate_factor),
    );

    Ok(ObjectBehavior::Smoke { state })
}

/// Builds a mine-field behavior and binds its explosion specification.
fn build_mine_field_behavior(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    origin_engine: EnginePosition,
) -> Result<ObjectBehavior, GameplayError> {
    let state = MineFieldState::from_record(record, origin_engine)?;

    task.object.object_explosion.explosion_spec = Some(state.spec.clone());

    Ok(ObjectBehavior::MineField { state })
}

/// Reports whether one task type declares the shared explodable field group.
fn has_explodable_fields(task_type: Option<TaskType>) -> bool {
    matches!(
        task_type,
        Some(
            TaskType::ExplodeObject
                | TaskType::AlarmControl
                | TaskType::Terminal
                | TaskType::Generator
                | TaskType::Radio
                | TaskType::SecurityCameraControl
                | TaskType::Siren
                | TaskType::GenericTba
                | TaskType::PlaceExplosiveTba
        )
    )
}

/// Validates required script field presence after type-specific parsing.
fn validate_required_fields(
    record: &GameplayTaskRecord,
    task_type: Option<TaskType>,
) -> Result<(), GameplayError> {
    let type_name = record.type_name.as_str();

    for field in required_expressions(task_type) {
        if field_expression(record, field).is_none() {
            return Err(GameplayError::missing_field(record, type_name, field));
        }
    }

    for field in required_floats(task_type) {
        if field_float(record, field).is_none() {
            return Err(GameplayError::missing_field(record, type_name, field));
        }
    }

    for field in required_bools(task_type) {
        if field_bool(record, field).is_none() {
            return Err(GameplayError::missing_field(record, type_name, field));
        }
    }

    for field in required_texts(task_type) {
        if field_text(record, field).is_none() {
            return Err(GameplayError::missing_field(record, type_name, field));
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
        Some(TaskType::Siren) => &["On Expression", "Explosion expression"],
        Some(TaskType::AlarmLight) => &["On expression"],
        Some(TaskType::RotatingObject) => &["On expression"],
        Some(TaskType::ComputerHilight) => &["Hilight"],
        Some(TaskType::HumanPlayerInput) => &["Mapcomputer on expression"],
        Some(TaskType::Train) => &["Play Sound"],
        Some(TaskType::Car | TaskType::Heli | TaskType::Plane) => &["Play sound"],
        Some(TaskType::LevelTimer) => &["On", "Reset"],
        Some(TaskType::LevelFlow) => &["Complete", "Failed"],
        Some(TaskType::ConditionalContainer) => &["Condition", "Run at start", "Run at stop"],
        Some(TaskType::ConditionalSound) => &["Condition"],
        Some(TaskType::AiStationaryGunHolder) => &["On expression", "Team expression"],
        Some(TaskType::BinocularOverlayHolder) => &["Visible expression"],
        _ => &[],
    }
}

/// Returns floating-point fields every task of one type must declare.
fn required_floats(task_type: Option<TaskType>) -> &'static [&'static str] {
    match task_type {
        Some(TaskType::AmbientArea) => &["Min Delay", "Random wait"],
        Some(TaskType::AiStationaryGunHolder) => {
            &["Viewcone Alpha", "Viewcone Gamma", "Viewcone Length"]
        }
        Some(TaskType::Generator) => &["Explosion delay", "Seconds until power backup"],
        Some(
            TaskType::AlarmControl
            | TaskType::ExplodeObject
            | TaskType::Terminal
            | TaskType::GenericTba
            | TaskType::PlaceExplosiveTba
            | TaskType::SecurityCameraControl
            | TaskType::Radio
            | TaskType::Siren,
        ) => &["Explosion delay"],
        _ => &[],
    }
}

/// Returns boolean fields every task of one type must declare.
fn required_bools(task_type: Option<TaskType>) -> &'static [&'static str] {
    match task_type {
        Some(TaskType::Generator) => &["Use backup timer"],
        Some(TaskType::GenericTba | TaskType::PlaceExplosiveTba) => &["Explodable"],
        Some(TaskType::RotatingObject | TaskType::Switch) => &["Destructable"],
        Some(TaskType::HumanPlayerInput) => &["Record", "Playback"],
        _ => &[],
    }
}

/// Returns fixed-text sound fields every task of one type must declare.
fn required_texts(task_type: Option<TaskType>) -> &'static [&'static str] {
    match task_type {
        Some(TaskType::AmbientArea) => &["SoundDef"],
        Some(TaskType::Generator) => &["Run sound", "Shutdown sound"],
        Some(TaskType::Radio) => &[
            "Radio sound 0",
            "Radio sound 1",
            "Radio sound 2",
            "Radio sound 3",
            "Shutdown sound",
        ],
        Some(TaskType::Siren) => &["Working Sound", "Faulty Sound"],
        Some(TaskType::AlarmLight) => &["On sound", "Explode sound"],
        Some(TaskType::RotatingObject) => &["Rotate sound"],
        Some(TaskType::ComputerHilight) => &[
            "TaskID",
            "Click to select sprite",
            "Marker mesh",
            "Marker color",
            "Title text resource",
            "Info text resource",
        ],
        Some(TaskType::HumanPlayerInput) => &["File"],
        _ => &[],
    }
}

/// Reads one required text field or fails closed with the object task name.
pub(in crate::flow) fn required_text(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<String, GameplayError> {
    field_text(record, field).ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

impl GameplayError {
    /// Builds one fail-closed missing-object-field error.
    pub(in crate::flow) fn missing_field(
        record: &GameplayTaskRecord,
        type_name: &str,
        field: &str,
    ) -> Self {
        Self::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!("{type_name} task is missing its {field} field"),
        )
    }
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

/// Reads one projected three-channel colour field.
pub(in crate::flow) fn field_color(
    record: &GameplayTaskRecord,
    name: &str,
) -> Option<igix_mission::ColorRgb> {
    match &record.field(name)?.value {
        GameplayFieldValue::Color { value } => Some(*value),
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

/// Three authored numeric components read from a triple-valued task field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct TaskTriple {
    /// First stored component in row-major field order.
    pub(in crate::flow) first: f32,

    /// Second stored component in row-major field order.
    pub(in crate::flow) second: f32,

    /// Third stored component in row-major field order.
    pub(in crate::flow) third: f32,
}

impl TaskTriple {
    /// Reads one projected three-number tuple field.
    pub(in crate::flow) fn read(record: &GameplayTaskRecord, name: &str) -> Option<Self> {
        match &record.field(name)?.value {
            GameplayFieldValue::Triple {
                first,
                second,
                third,
            } => Some(Self {
                first: *first,
                second: *second,
                third: *third,
            }),
            _ => None,
        }
    }
}
