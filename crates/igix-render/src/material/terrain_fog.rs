//! Alpha-blended terrain fog overlay material.

use bevy::math::Vec3;
use igix_world::MaterialDrawState;

use super::prelude::*;
use super::terrain::TerrainUniform;
use crate::shader::TERRAIN_FOG_SHADER;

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
    pub(crate) fn new(uniform: TerrainUniform, state: MaterialDrawState) -> Self {
        Self { uniform, state }
    }

    /// Updates the camera position and forward vector in the fog uniform.
    pub(crate) fn set_camera(&mut self, position: Vec3, forward: Vec3) {
        self.uniform.set_camera(position, forward);
    }
}

impl_legacy_material!(
    TerrainFogMaterial,
    vertex ShaderRef::Default,
    fragment TERRAIN_FOG_SHADER.into(),
    depth_bias TERRAIN_FOG_DEPTH_BIAS,
    alpha |material: &TerrainFogMaterial| alpha_mode_for(material.state.blend)
);
