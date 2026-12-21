//! Fence and wire task record projections.

use igix_mission_derive::TaskExtractor;

use crate::value::{ObjectPosition, TaskHeader};

/// Typed `Fence` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Fence], store = static_objects::fences)]
pub struct FenceRecord {
    /// Raw task metadata for `FenceRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `FenceRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Rotation heading and model stem for `FenceRecord`.
    #[task(component)]
    pub heading_model: crate::placements::YawModelFields,

    /// Electric fence expression for `FenceRecord`.
    #[task(field = "Electric Expression", ty = VarString)]
    pub electric_expression: String,
}

/// Typed linear `Wire` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Wire], store = static_objects::wires)]
pub struct WireRecord {
    /// Raw task metadata for `WireRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// First raw endpoint for `WireRecord`.
    #[task(field = "Start position")]
    pub start: ObjectPosition,

    /// Second raw endpoint for `WireRecord`.
    #[task(field = "Stop position")]
    pub stop: ObjectPosition,

    /// Wire model stem for `WireRecord`.
    #[task(field = "Model", ty = StringShort)]
    pub model: String,
}
