//! Duplicate identifier and table-index validation for mission extraction.

use std::collections::HashSet;

use igix_qvm::RecordedCall;

use crate::error::{MissionError, MissionErrorKind};

/// Tracks identifiers already reserved by one mission extraction builder.
#[derive(Debug, Default)]
pub(super) struct SeenIds {
    /// Non-negative task ids already registered for duplicate checks.
    task_ids: HashSet<i32>,

    /// Tile-set indices already registered for duplicate checks.
    tile_map_ids: HashSet<i32>,

    /// Material indices already registered for duplicate checks.
    material_ids: HashSet<i32>,
}

impl SeenIds {
    /// Reserves one non-negative task id or reports a duplicate task error.
    pub(super) fn reserve_task_id(
        &mut self,
        task_id: i32,
        call: &RecordedCall,
    ) -> Result<(), MissionError> {
        if task_id < 0 || self.task_ids.insert(task_id) {
            return Ok(());
        }

        Err(MissionError::at(
            MissionErrorKind::DuplicateTaskId,
            &call.script,
            call.pc,
            format!("task id {task_id} was already registered"),
        ))
    }

    /// Reserves one tile-set table index or reports a duplicate-table error.
    pub(super) fn reserve_tile_set(
        &mut self,
        tile_set_index: i32,
        call: &RecordedCall,
    ) -> Result<(), MissionError> {
        if self.tile_map_ids.insert(tile_set_index) {
            return Ok(());
        }

        Err(MissionError::at(
            MissionErrorKind::DuplicateTableIndex,
            &call.script,
            call.pc,
            format!("duplicate tile-set index {tile_set_index}"),
        ))
    }

    /// Reserves one material table index or reports a duplicate-table error.
    pub(super) fn reserve_material(
        &mut self,
        material_index: i32,
        call: &RecordedCall,
    ) -> Result<(), MissionError> {
        if self.material_ids.insert(material_index) {
            return Ok(());
        }

        Err(MissionError::at(
            MissionErrorKind::DuplicateTableIndex,
            &call.script,
            call.pc,
            format!("duplicate material index {material_index}"),
        ))
    }
}
