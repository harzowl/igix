//! Loaded `ComputerHilight` marker fields and highlight expression state.

use igix_core::EnginePosition;

use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::types::ComputerHighlight;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

use super::init::{field_position, required_text};

/// Loaded computer-map highlight marker fields and live visibility state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ComputerHilightState {
    /// Whether the authored `Hilight` expression last evaluated true.
    pub(in crate::flow) active: bool,

    /// Render-local marker position.
    pub(in crate::flow) position: WorldVector,

    /// Parsed task ids receiving computer-object marker events.
    pub(in crate::flow) target_task_ids: Vec<i32>,

    /// Authored map sprite selection token.
    pub(in crate::flow) click_sprite: String,

    /// Authored marker mesh resource token.
    pub(in crate::flow) marker_mesh: String,

    /// Authored marker color resource token.
    pub(in crate::flow) marker_color: String,

    /// Authored title localized text resource key.
    pub(in crate::flow) title_text_resource: String,

    /// Authored information localized text resource key.
    pub(in crate::flow) info_text_resource: String,
}

impl ComputerHilightState {
    /// Loads and validates required fields from one projected `ComputerHilight` record.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let type_name = "ComputerHilight";
        let position = field_position(record, "Position")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Position"))?;
        let task_ids = required_text(record, type_name, "TaskID")?;
        let target_task_ids = parse_task_id_list(&task_ids, &record.header.script_name)?;

        Ok(Self {
            active: false,
            position: position.object_to_local(origin_engine),
            target_task_ids,
            click_sprite: required_text(record, type_name, "Click to select sprite")?,
            marker_mesh: required_text(record, type_name, "Marker mesh")?,
            marker_color: required_text(record, type_name, "Marker color")?,
            title_text_resource: required_text(record, type_name, "Title text resource")?,
            info_text_resource: required_text(record, type_name, "Info text resource")?,
        })
    }

    /// Builds the public snapshot for this highlight task.
    pub(in crate::flow) fn snapshot(&self, task_id: i32) -> ComputerHighlight {
        ComputerHighlight {
            task_id,
            active: self.active,
            position: self.position,
            target_task_ids: self.target_task_ids.clone(),
            click_sprite: self.click_sprite.clone(),
            marker_mesh: self.marker_mesh.clone(),
            marker_color: self.marker_color.clone(),
            title_text_resource: self.title_text_resource.clone(),
            info_text_resource: self.info_text_resource.clone(),
        }
    }
}

/// Parses a space/comma separated digit list with inclusive `-` ranges.
pub(in crate::flow) fn parse_task_id_list(
    source: &str,
    script_name: &str,
) -> Result<Vec<i32>, GameplayError> {
    let bytes = source.as_bytes();
    let mut cursor = 0;
    let mut values = Vec::new();
    let mut range_active = false;

    while cursor < bytes.len() {
        let byte = bytes[cursor];

        if byte == b'-' {
            range_active = true;
            cursor += 1;
            continue;
        }

        if !byte.is_ascii_digit() {
            range_active = false;
            cursor += 1;
            continue;
        }

        let parsed = parse_next_id(source, cursor, script_name)?;

        cursor = parsed.next_cursor;

        let value = parsed.value;

        if range_active {
            extend_task_id_range(&mut values, value);
            range_active = false;
        }

        if values.len() >= 64 {
            break;
        }

        values.push(value);
    }

    Ok(values)
}

/// One parsed decimal task id and the cursor immediately after it.
struct ParsedTaskId {
    /// Parsed integer value.
    value: i32,

    /// Byte offset immediately after the decimal digits.
    next_cursor: usize,
}

/// Reads one decimal task id starting at a digit byte offset.
fn parse_next_id(
    source: &str,
    start: usize,
    script_name: &str,
) -> Result<ParsedTaskId, GameplayError> {
    let bytes = source.as_bytes();
    let mut end = start;

    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }

    let value = source[start..end].parse::<i32>().map_err(|_| {
        GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            script_name,
            format!("ComputerHilight TaskID contains invalid integer '{source}'"),
        )
    })?;

    Ok(ParsedTaskId {
        value,
        next_cursor: end,
    })
}

/// Expands an inclusive `a-b` range between the last id and the new endpoint.
fn extend_task_id_range(values: &mut Vec<i32>, end: i32) {
    let Some(&previous) = values.last() else {
        return;
    };
    let mut next = previous.saturating_add(1);

    while next < end && values.len() < 64 {
        values.push(next);
        next = next.saturating_add(1);
    }
}

impl MissionFlowRuntime {
    /// Advances one `ComputerHilight` marker expression state.
    pub(in crate::flow) fn step_computer_hilight(&mut self, index: usize) {
        let active = self.expression_truthy(index, "Hilight").unwrap_or(false);

        if let ObjectBehavior::ComputerHilight { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            state.active = active;
        }
    }
}

use super::ObjectBehavior;
