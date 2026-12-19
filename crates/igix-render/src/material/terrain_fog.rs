//! Alpha-blended terrain fog overlay material.

use igix_world::MaterialDrawState;

use super::prelude::*;
use super::terrain::TerrainUniform;
use crate::shader::{TERRAIN_FOG_SHADER, TERRAIN_VERTEX_SHADER};

/// Terrain fog overlay draws after lightmaps and before transparent models.
pub(crate) const TERRAIN_FOG_DEPTH_BIAS: f32 = -600_000_000.0;

/// Alpha-blended terrain fog overlay bound to shared terrain fog constants.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct TerrainFogMaterial {
    /// Terrain fog and camera constants.
    #[uniform(0)]
    uniform: TerrainUniform,

    /// Explicit legacy fog-overlay draw state.
    state: MaterialDrawState,
}

impl TerrainFogMaterial {
    /// Creates a terrain fog overlay material for one draw state.
    pub(crate) fn new(mut uniform: TerrainUniform, state: MaterialDrawState) -> Self {
        uniform.morph.z = 1.0;

        Self { uniform, state }
    }

    /// Returns the fog material uniform for unit-test inspection.
    #[cfg(test)]
    pub(crate) fn uniform(&self) -> &TerrainUniform {
        &self.uniform
    }
}

impl_legacy_material!(
    TerrainFogMaterial,
    vertex TERRAIN_VERTEX_SHADER.into(),
    fragment TERRAIN_FOG_SHADER.into(),
    depth_bias TERRAIN_FOG_DEPTH_BIAS,
    alpha |material: &TerrainFogMaterial| alpha_mode_for(material.state.blend)
);
