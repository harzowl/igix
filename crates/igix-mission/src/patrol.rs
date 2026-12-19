//! Typed `PatrolPath`, `PatrolPathCommand` and `HumanAI` projections.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{TaskHeader, task_reader};

/// Typed `PatrolPath` container task.
#[derive(Debug, Clone, PartialEq)]
pub struct PatrolPathRecord {
    /// Raw task metadata.
    pub header: TaskHeader,
}

/// Typed `PatrolPathCommand` step inside one patrol path.
#[derive(Debug, Clone, PartialEq)]
pub struct PatrolPathCommandRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Numeric command code stored by the task.
    pub command: i32,

    /// Numeric command parameter such as node id, delay ticks or clip id.
    pub parameter: i32,
}

/// Typed `HumanAI` task attached to a soldier.
#[derive(Debug, Clone, PartialEq)]
pub struct HumanAiRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Script AI type string such as `AITYPE_PATROL_AK`.
    pub ai_type: String,

    /// Navigation graph identifier used by the AI.
    pub graph_id: i32,
}

/// Extracts one `PatrolPath` container record.
pub(crate) fn extract_patrol_path(_call: &RecordedCall, header: TaskHeader) -> PatrolPathRecord {
    PatrolPathRecord { header }
}

/// Extracts one `PatrolPathCommand` record.
pub(crate) fn extract_patrol_command(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<PatrolPathCommandRecord, MissionError> {
    let mut reader = task_reader(call, "PatrolPathCommand");

    Ok(PatrolPathCommandRecord {
        header,
        command: reader.int("Command")?,
        parameter: reader.int("Command Parameter")?,
    })
}

/// Extracts one `HumanAI` record.
pub(crate) fn extract_human_ai(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<HumanAiRecord, MissionError> {
    let mut reader = task_reader(call, "HumanAI");

    Ok(HumanAiRecord {
        header,
        ai_type: reader.string("AI Type")?,
        graph_id: reader.int("Graph ID")?,
    })
}
