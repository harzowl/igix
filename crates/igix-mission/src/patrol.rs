//! Typed `PatrolPath`, `PatrolPathCommand` and `HumanAI` projections.

use igix_mission_derive::TaskExtractor;

use crate::value::TaskHeader;

/// Typed `PatrolPath` container task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [PatrolPath], store = models::patrol_paths)]
pub struct PatrolPathRecord {
    /// Raw task metadata for `PatrolPathRecord`.
    #[task(header)]
    pub header: TaskHeader,
}

/// Typed `PatrolPathCommand` step inside one patrol path.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [PatrolPathCommand], store = models::patrol_commands)]
pub struct PatrolPathCommandRecord {
    /// Raw task metadata for `PatrolPathCommandRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Numeric command code stored by the task for `PatrolPathCommandRecord`.
    #[task(field = "Command")]
    pub command: i32,

    /// Numeric command parameter such as node id, delay ticks or clip id for `PatrolPathCommandRecord`.
    #[task(field = "Command Parameter")]
    pub parameter: i32,
}

/// Typed `HumanAI` task attached to a soldier.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [HumanAI], store = models::human_ai)]
pub struct HumanAiRecord {
    /// Raw task metadata for `HumanAiRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Script AI type string such as `AITYPE_PATROL_AK` for `HumanAiRecord`.
    #[task(field = "AI Type", ty = StringMedium)]
    pub ai_type: String,

    /// Navigation graph identifier used by the AI for `HumanAiRecord`.
    #[task(field = "Graph ID")]
    pub graph_id: i32,
}
