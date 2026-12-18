//! Model-section material with vertex lighting and per-object fog uniforms.

use bevy::math::Vec4;
use igix_world::MaterialDrawState;

use super::prelude::*;
use crate::shader::MODEL_SHADER;

/// Uniform block consumed by the model WESL vertex and fragment stages.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct ModelUniform {
    /// Category ambient colour in display-space RGB.
    pub ambient: Vec4,

    /// Normalized light direction in XYZ and object-lighting enable in W.
    pub light_direction: Vec4,

    /// Front-facing diffuse colour in RGB.
    pub light_front: Vec4,

    /// Back-facing diffuse colour in RGB.
    pub light_back: Vec4,

    /// Category fog colour in RGB.
    pub fog_colour: Vec4,

    /// Fog start, end, enable flag and unused padding.
    pub fog_range: Vec4,

    /// Alpha threshold and enable flag in X/Y with reserved values in Z/W.
    pub alpha: Vec4,
}

/// Material asset for one textured model section instance.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct ModelMaterial {
    /// Lighting, fog and alpha-test constants uploaded to the shader.
    #[uniform(0)]
    uniform: ModelUniform,

    /// Section diffuse texture; untextured sections bind the white fallback.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// World material draw-state descriptor used for pipeline specialization.
    state: MaterialDrawState,
}

impl ModelMaterial {
    /// Creates a model material from its texture, draw state and uniform values.
    pub(crate) fn new(
        texture: Handle<Image>,
        state: MaterialDrawState,
        uniform: ModelUniform,
    ) -> Self {
        Self {
            uniform,
            texture,
            state,
        }
    }

    /// Returns the current fog-range uniform for cheap change comparison.
    pub(crate) fn fog_range(&self) -> Vec4 {
        self.uniform.fog_range
    }

    /// Replaces the fog-range uniform without touching other per-object values.
    pub(crate) fn set_fog_range(&mut self, fog_range: Vec4) {
        self.uniform.fog_range = fog_range;
    }

    /// Returns the shader uniform for unit-test inspection.
    #[cfg(test)]
    pub(crate) fn uniform(&self) -> &ModelUniform {
        &self.uniform
    }
}

impl_legacy_material!(
    ModelMaterial,
    vertex MODEL_SHADER.into(),
    fragment MODEL_SHADER.into(),
    depth_bias 0.0,
    alpha |material: &ModelMaterial| alpha_mode_for(material.state.blend)
);
