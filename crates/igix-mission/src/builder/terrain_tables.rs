//! Terrain tile-map and material callback handling.

use igix_qvm::RecordedCall;

use crate::error::{MissionError, MissionErrorKind};
use crate::terrain::{extract_material, extract_tile_map};

use super::Builder;

impl Builder {
    /// Adds one terrain tile map while rejecting duplicate table indices.
    pub(crate) fn add_tile_map(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let tile_map = extract_tile_map(call)?;

        if !self.tile_map_ids.insert(tile_map.tile_set_index) {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateTableIndex,
                &call.script,
                call.pc,
                format!("duplicate tile-set index {}", tile_map.tile_set_index),
            ));
        }

        self.terrain.tile_maps.push(tile_map);

        Ok(())
    }

    /// Adds one terrain material while rejecting duplicate table indices.
    pub(crate) fn add_material(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let material = extract_material(call)?;

        if !self.material_ids.insert(material.material_index) {
            return Err(MissionError::at(
                MissionErrorKind::DuplicateTableIndex,
                &call.script,
                call.pc,
                format!("duplicate material index {}", material.material_index),
            ));
        }

        self.terrain.materials.push(material);

        Ok(())
    }
}
