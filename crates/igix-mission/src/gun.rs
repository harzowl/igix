//! Typed `Gun` task projections attached to character and player tasks.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{TaskHeader, task_reader};

/// Typed `Gun`/specialized gun child task projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GunRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored weapon script id such as `WEAPON_ID_AK47`.
    pub weapon_id: String,

    /// Authored weapon slot index.
    pub slot: i32,
}

/// Reports whether one task type is a gun attachment task.
pub(crate) fn is_gun_task_type(type_name: &str) -> bool {
    type_name.starts_with("Gun") && type_name != "GunPickup"
}

/// Extracts one `Gun` child task from its two authored fields.
pub(crate) fn extract_gun(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
) -> Result<GunRecord, MissionError> {
    let mut reader = task_reader(call, type_name);

    Ok(GunRecord {
        header,
        weapon_id: reader.string("ID")?,
        slot: reader.int("Slot")?,
    })
}
