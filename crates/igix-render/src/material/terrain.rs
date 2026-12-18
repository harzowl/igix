//! Terrain base, additive secondary and multiplicative lightmap materials.

use bevy::math::{Vec3, Vec4};
use igix_world::{MaterialDrawState, SceneColor};

use super::prelude::*;
use crate::shader::{TERRAIN_ADDITIVE_SHADER, TERRAIN_BASE_SHADER, TERRAIN_LIGHTMAP_SHADER};

/// Terrain additive draws sort after clouds and before lightmaps.
pub(crate) const TERRAIN_ADDITIVE_DEPTH_BIAS: f32 = -800_000_000.0;

/// Terrain lightmap draws sort after additive passes and before fog overlay.
pub(crate) const TERRAIN_LIGHTMAP_DEPTH_BIAS: f32 = -700_000_000.0;

/// Uniform block shared by the terrain base and additive surface shaders.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct TerrainUniform {
    /// Camera translation in render-local metres with unused W padding.
    pub camera_position: Vec4,

    /// Normalized camera forward vector with unused W padding.
    pub camera_forward: Vec4,

    /// Terrain category fog colour in RGB.
    pub fog_colour: Vec4,

    /// Exponential fog rate per metre in X with reserved values in YZW.
    pub params: Vec4,
}

impl TerrainUniform {
    /// Builds terrain fog constants and initial camera values for the spawn view.
    pub(crate) fn new(
        camera_position: Vec3,
        camera_forward: Vec3,
        fog_colour: SceneColor,
        fog_rate: f32,
    ) -> Self {
        let colour = fog_colour.clamped();

        Self {
            camera_position: camera_position.extend(1.0),
            camera_forward: camera_forward.extend(0.0),
            fog_colour: Vec4::new(colour.red, colour.green, colour.blue, 0.0),
            params: Vec4::new(fog_rate, 0.0, 0.0, 0.0),
        }
    }

    /// Updates the camera basis used by the terrain fog depth calculation.
    ///
    /// Returns `true` when the uniform changed, avoiding needless asset writes
    /// while the camera remains stationary.
    pub(crate) fn set_camera(&mut self, camera_position: Vec3, camera_forward: Vec3) -> bool {
        let next_position = camera_position.extend(1.0);
        let next_forward = camera_forward.extend(0.0);

        if self.camera_position == next_position && self.camera_forward == next_forward {
            return false;
        }

        self.camera_position = next_position;
        self.camera_forward = next_forward;

        true
    }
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

        impl $name {
            /// Creates a terrain material for one atlas texture and draw state.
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

            /// Updates the camera position and forward vector in the fog uniform.
            pub(crate) fn set_camera(&mut self, camera_position: Vec3, camera_forward: Vec3) {
                set_terrain_uniform_camera(&mut self.uniform, camera_position, camera_forward);
            }
        }

        impl_legacy_material!(
            $name,
            vertex ShaderRef::Default,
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
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct TerrainLightmapMaterial {
    /// Decoded lightmap texture sampled through projection lightmap UVs.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// Explicit legacy lightmap-pass draw state.
    state: MaterialDrawState,
}

impl TerrainLightmapMaterial {
    /// Creates a multiplicative lightmap material for one chunk texture.
    pub(crate) fn new(texture: Handle<Image>, state: MaterialDrawState) -> Self {
        Self { texture, state }
    }
}

impl_legacy_material!(
    TerrainLightmapMaterial,
    vertex ShaderRef::Default,
    fragment TERRAIN_LIGHTMAP_SHADER.into(),
    depth_bias TERRAIN_LIGHTMAP_DEPTH_BIAS,
    alpha |material: &TerrainLightmapMaterial| alpha_mode_for(material.state.blend)
);

/// Applies camera changes to one shared terrain fog uniform.
fn set_terrain_uniform_camera(
    uniform: &mut TerrainUniform,
    camera_position: Vec3,
    camera_forward: Vec3,
) {
    uniform.set_camera(camera_position, camera_forward);
}
