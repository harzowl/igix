//! Native object model selection driven by live task-state flags.

use std::collections::BTreeMap;

use igix_mission::TaskType;

use crate::error::GameplayError;
use crate::mission::GameplayTaskRecord;

use super::init::required_text;

/// Authored model variants for one state-bearing mission object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::flow) enum ObjectPresentation {
    /// Task type has no selectable model variants.
    #[default]
    None,

    /// Switch models for on/off, pressed and destroyed states.
    Switch {
        /// Released on model.
        on: String,

        /// Pressed on model.
        on_pressed: String,

        /// Released off model.
        off: String,

        /// Pressed off model.
        off_pressed: String,

        /// Destroyed switch model.
        destroyed: String,
    },

    /// Explodable object intact and destroyed models.
    Pair {
        /// Intact object model.
        intact: String,

        /// Destroyed object model.
        destroyed: String,
    },

    /// Alarm-light on, off and destroyed models.
    AlarmLight {
        /// Model shown while the alarm is active.
        on: String,

        /// Model shown while the alarm is inactive.
        off: String,

        /// Model shown after destruction.
        destroyed: String,
    },
}

impl ObjectPresentation {
    /// Builds presentation variants from one projected object task record.
    pub(in crate::flow) fn from_record(
        task_type: Option<TaskType>,
        record: &GameplayTaskRecord,
    ) -> Result<Self, GameplayError> {
        let type_name = record.type_name.as_str();
        let presentation = match task_type {
            Some(TaskType::Switch) => Self::Switch {
                on: required_text(record, type_name, "On model")?,
                on_pressed: required_text(record, type_name, "On pressed model")?,
                off: required_text(record, type_name, "Off model")?,
                off_pressed: required_text(record, type_name, "Off pressed model")?,
                destroyed: required_text(record, type_name, "Destroyed model")?,
            },
            Some(TaskType::AlarmLight) => Self::AlarmLight {
                on: required_text(record, type_name, "On model")?,
                off: required_text(record, type_name, "Off model")?,
                destroyed: required_text(record, type_name, "Destroyde model")?,
            },
            Some(TaskType::SecurityCamera) => Self::Pair {
                intact: required_text(record, type_name, "Camera Model")?,
                destroyed: required_text(record, type_name, "Camera Destroyed Model")?,
            },
            Some(
                TaskType::Terminal
                | TaskType::ExplodeObject
                | TaskType::AlarmControl
                | TaskType::Generator
                | TaskType::Radio
                | TaskType::SecurityCameraControl
                | TaskType::Siren
                | TaskType::GenericTba
                | TaskType::PlaceExplosiveTba,
            ) => Self::Pair {
                intact: required_text(record, type_name, "Model")?,
                destroyed: required_text(record, type_name, "Destroyed model")?,
            },
            _ => Self::None,
        };

        Ok(presentation)
    }

    /// Reports whether this task type carries selectable model variants.
    pub(in crate::flow) fn is_selectable(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// Selects the currently visible model stem from task flags.
    pub(in crate::flow) fn model(&self, flags: &BTreeMap<String, bool>) -> Option<String> {
        match self {
            Self::None => None,
            Self::Switch {
                on,
                on_pressed,
                off,
                off_pressed,
                destroyed,
            } => select_switch_model(
                flags.get("isDestroyed").copied().unwrap_or(false),
                flags.get("isOn").copied().unwrap_or(false),
                flags.get("isPressed").copied().unwrap_or(false),
                &SwitchModels {
                    off,
                    off_pressed,
                    on,
                    on_pressed,
                    destroyed,
                },
            ),
            Self::Pair { intact, destroyed } => select_pair(
                flags.get("isDestroyed").copied().unwrap_or(false)
                    || flags.get("isExploded").copied().unwrap_or(false),
                intact,
                destroyed,
            ),
            Self::AlarmLight { on, off, destroyed } => select_alarm_light_model(
                flags.get("isDestroyed").copied().unwrap_or(false),
                flags.get("isOn").copied().unwrap_or(false),
                on,
                off,
                destroyed,
            ),
        }
    }
}

/// Selects one alarm-light model for destroyed, on and off states.
fn select_alarm_light_model(
    destroyed: bool,
    on: bool,
    on_model: &str,
    off_model: &str,
    destroyed_model: &str,
) -> Option<String> {
    if destroyed {
        return usable_model(destroyed_model);
    }

    if on {
        usable_model(on_model).or_else(|| usable_model(off_model))
    } else {
        usable_model(off_model).or_else(|| usable_model(on_model))
    }
}

/// Named switch model variants passed to state-based selection.
struct SwitchModels<'a> {
    /// Model used while the switch is released and off.
    off: &'a String,

    /// Model used while the switch is pressed and off.
    off_pressed: &'a String,

    /// Model used while the switch is released and on.
    on: &'a String,

    /// Model used while the switch is pressed and on.
    on_pressed: &'a String,

    /// Model used after the switch has been destroyed.
    destroyed: &'a String,
}

/// Selects the switch model for destroyed, on/off and pressed combinations.
fn select_switch_model(
    destroyed: bool,
    on: bool,
    pressed: bool,
    models: &SwitchModels<'_>,
) -> Option<String> {
    if destroyed {
        return usable_model(models.destroyed);
    }

    let (primary, same_state) = match (on, pressed) {
        (true, true) => (models.on_pressed, models.on),
        (true, false) => (models.on, models.on),
        (false, true) => (models.off_pressed, models.off),
        (false, false) => (models.off, models.off),
    };
    let alternate = if on { models.off } else { models.on };

    usable_model(primary)
        .or_else(|| usable_model(same_state))
        .or_else(|| usable_model(alternate))
}

/// Selects one intact or destroyed model variant.
fn select_pair(destroyed: bool, intact: &str, destroyed_model: &str) -> Option<String> {
    if destroyed {
        usable_model(destroyed_model)
    } else {
        usable_model(intact)
    }
}

/// Converts one trimmed non-placeholder model stem into an owned string.
fn usable_model(model: &str) -> Option<String> {
    let trimmed = model.trim();

    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("waypoint")
        || trimmed.eq_ignore_ascii_case("none")
    {
        None
    } else {
        Some(trimmed.to_owned())
    }
}
