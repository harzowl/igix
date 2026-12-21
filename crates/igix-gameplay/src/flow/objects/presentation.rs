//! Native object model selection driven by live task-state flags.

use std::collections::BTreeMap;

use igix_mission::TaskType;

use crate::error::GameplayError;
use crate::mission::GameplayTaskRecord;

use super::init::{field_text, missing_field};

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

    /// Terminal intact and destroyed models.
    Terminal {
        /// Intact terminal model.
        intact: String,

        /// Destroyed terminal model.
        destroyed: String,
    },

    /// Explode-object intact and destroyed models.
    ExplodeObject {
        /// Intact object model.
        intact: String,

        /// Destroyed object model.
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
            Some(TaskType::Terminal) => Self::Terminal {
                intact: required_text(record, type_name, "Model")?,
                destroyed: required_text(record, type_name, "Destroyed model")?,
            },
            Some(TaskType::ExplodeObject) => Self::ExplodeObject {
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
                [on, on_pressed, off, off_pressed, destroyed],
            ),
            Self::Terminal { intact, destroyed } => select_pair(
                flags.get("isExploded").copied().unwrap_or(false),
                intact,
                destroyed,
            ),
            Self::ExplodeObject { intact, destroyed } => select_pair(
                flags.get("isExploded").copied().unwrap_or(false),
                intact,
                destroyed,
            ),
        }
    }
}

/// Reads one required model field, failing closed when the declaration is absent.
fn required_text(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<String, GameplayError> {
    field_text(record, field).ok_or_else(|| missing_field(record, type_name, field))
}

/// Selects the switch model for destroyed, on/off and pressed combinations.
fn select_switch_model(
    destroyed: bool,
    on: bool,
    pressed: bool,
    models: [&String; 5],
) -> Option<String> {
    if destroyed {
        return usable_model(models[4]);
    }

    let (primary, same_state) = match (on, pressed) {
        (true, true) => (models[1], models[0]),
        (true, false) => (models[0], models[0]),
        (false, true) => (models[3], models[2]),
        (false, false) => (models[2], models[2]),
    };
    let alternate = if on { models[2] } else { models[0] };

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
