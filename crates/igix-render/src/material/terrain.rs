//! Terrain base, additive secondary and multiplicative lightmap materials.

use std::fmt;

use bevy::math::Vec4;
use igix_world::{MaterialDrawState, SceneColor, TERRAIN_LOD_GRID_SIZE};

use super::prelude::*;
use crate::shader::{
    TERRAIN_ADDITIVE_SHADER, TERRAIN_BASE_SHADER, TERRAIN_LIGHTMAP_SHADER, TERRAIN_VERTEX_SHADER,
};

/// Terrain additive draws sort after clouds and before lightmaps.
pub(crate) const TERRAIN_ADDITIVE_DEPTH_BIAS: f32 = -800_000_000.0;

/// Terrain lightmap draws sort after additive passes and before transparent models.
pub(crate) const TERRAIN_LIGHTMAP_DEPTH_BIAS: f32 = -700_000_000.0;

/// Uniform block shared by terrain pass materials.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct TerrainUniform {
    /// Terrain category fog colour in RGB.
    pub fog_colour: Vec4,

    /// Exponential fog rate in X, mipmap LOD bias in Y and reserved ZW.
    pub params: Vec4,

    /// Morph grid offset in X, distance factor in Y and reserved values in Z and W.
    pub morph: Vec4,
}

impl TerrainUniform {
    /// Builds static terrain fog, mipmap bias and morph constants shared by pass materials.
    pub(crate) fn new(fog_colour: SceneColor, fog_rate: f32, mip_bias: f32) -> Self {
        let colour = fog_colour.clamped();
        let grid_size = TERRAIN_LOD_GRID_SIZE;
        let offset = ((grid_size + 64) as f32 * 0.375 + 0.5).floor();
        let factor = 2.666_666_7_f32 / (grid_size - 64) as f32;

        Self {
            fog_colour: crate::vectors::vec4_rgb(colour.red, colour.green, colour.blue),
            params: crate::vectors::vec4_xy(fog_rate, mip_bias),
            morph: crate::vectors::vec4_xy(offset, factor),
        }
    }
}

/// Declares the constructor shared by terrain surface and lightmap materials.
macro_rules! terrain_material_constructor {
    ($name:ident) => {
        impl $name {
            /// Creates a terrain material for one texture, draw state and uniform.
            pub(crate) fn new(
                texture: Handle<Image>,
                state: MaterialDrawState,
                uniform: TerrainUniform,
            ) -> Self {
                Self {
                    uniform,
                    texture,
                    state,
                }
            }
        }
    };
}

/// Declares one texture-and-uniform terrain surface material type.
macro_rules! terrain_surface_material {
    ($name:ident, $shader:expr, $bias:expr) => {
        /// Terrain surface material bound to one atlas texture and draw state.
        #[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
        #[bind_group_data(PipelineStateKey)]
        pub(crate) struct $name {
            /// Terrain fog and camera constants.
            #[uniform(0)]
            uniform: TerrainUniform,

            /// Projection-B atlas texture for this terrain group.
            #[texture(1)]
            #[sampler(2)]
            texture: Handle<Image>,

            /// Explicit legacy terrain pass draw state.
            state: MaterialDrawState,
        }

        terrain_material_constructor!($name);

        impl_legacy_material!(
            $name,
            vertex TERRAIN_VERTEX_SHADER.into(),
            fragment $shader.into(),
            depth_bias $bias,
            alpha |material: &$name| alpha_mode_for(material.state.blend)
        );
    };
}

terrain_surface_material!(TerrainBaseMaterial, TERRAIN_BASE_SHADER, 0.0);
terrain_surface_material!(
    TerrainAdditiveMaterial,
    TERRAIN_ADDITIVE_SHADER,
    TERRAIN_ADDITIVE_DEPTH_BIAS
);

/// Multiplicative terrain lightmap material bound to one lightmap chunk.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct TerrainLightmapMaterial {
    /// Terrain morph constants consumed by the shared vertex shader.
    #[uniform(0)]
    uniform: TerrainUniform,

    /// Decoded lightmap texture sampled through projection lightmap UVs.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// Explicit legacy lightmap-pass draw state.
    state: MaterialDrawState,
}

impl fmt::Debug for TerrainLightmapMaterial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TerrainLightmapMaterial")
            .field("uniform", &self.uniform)
            .field("details", &self)
            .field("state", &self.state)
            .finish()
    }
}

terrain_material_constructor!(TerrainLightmapMaterial);

impl_legacy_material!(
    TerrainLightmapMaterial,
    vertex TERRAIN_VERTEX_SHADER.into(),
    fragment TERRAIN_LIGHTMAP_SHADER.into(),
    depth_bias TERRAIN_LIGHTMAP_DEPTH_BIAS,
    alpha |material: &TerrainLightmapMaterial| alpha_mode_for(material.state.blend)
);
