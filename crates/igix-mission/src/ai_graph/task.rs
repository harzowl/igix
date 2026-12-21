//! Typed `AIGraph` task extraction from bootstrap `Task_New` arguments.

use crate::error::MissionError;
use crate::extractor::RawTask;
use crate::value::{FieldReader, TaskHeader};

use super::{AiGraphRouteParams, AiGraphTaskRecord};

impl AiGraphTaskRecord {
    /// Extracts one `AIGraph` task's authored position and route parameters.
    pub(crate) fn extract(raw_task_index: usize, raw: &RawTask) -> Result<Self, MissionError> {
        let header = TaskHeader {
            raw_task_index,
            task_id: raw.task_id,
            script_name: raw.script_name.clone(),
        };
        let mut reader = FieldReader::new(&raw.script, raw.pc, "AIGraph", &raw.arguments[3..]);
        let position = reader.position("Graph position")?;

        reader.skip_typed("Update", crate::FieldType::BoolByte.width())?;

        let _ = reader.int("Graph data flag")?;
        let declared_max_nodes = reader.int("Graph data max nodes")?;
        let _ = reader.int("Graph data reserved")?;

        let params = AiGraphRouteParams {
            cover_mid_offset: f64::from(reader.float("Node cover midoffset")?),
            cover_top_offset: f64::from(reader.float("Node cover topoffset")?),
            max_height_difference: f64::from(
                reader.float("Max height difference between linked nodes")?,
            ),
            link_width: f64::from(reader.float("Width of node links")?),
            link_ground_distance: f64::from(reader.float("Link maximum distance to ground")?),
            precise_links: reader.bool("Use precise link method (SLOW!)")?,
            precise_step: f64::from(reader.float("Precise link method step value")?),
        };

        Ok(Self {
            header,
            position,
            declared_max_nodes,
            params,
        })
    }
}
