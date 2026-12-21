//! Terrain tile-map and material callback handling.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::terrain::{TerrainMaterial, TerrainTileMap};

use super::Builder;

impl Builder {
    /// Adds one terrain tile map while rejecting duplicate table indices.
    pub(crate) fn add_tile_map(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let tile_map = TerrainTileMap::extract(call)?;

        self.seen.reserve_tile_set(tile_map.tile_set_index, call)?;

        self.terrain.tile_maps.push(tile_map);

        Ok(())
    }

    /// Adds one terrain material while rejecting duplicate table indices.
    pub(crate) fn add_material(&mut self, call: &RecordedCall) -> Result<(), MissionError> {
        let material = TerrainMaterial::extract(call)?;

        self.seen.reserve_material(material.material_index, call)?;

        self.terrain.materials.push(material);

        Ok(())
    }
}
