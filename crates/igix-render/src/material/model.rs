//! Model-section material with vertex lighting and category fog constants.

use std::fmt;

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

    /// Exponential fog rate in X and enable flag in Y with reserved padding.
    pub fog: Vec4,

    /// Alpha threshold and enable flag in X/Y with reserved values in Z/W.
    pub alpha: Vec4,

    /// Baked lightmap enable in X and base-texture atlas enable in Y with reserved ZW.
    pub lightmap: Vec4,

    /// Additive-overlay output flag in X with reserved YZW.
    pub blend: Vec4,
}

/// Material asset for one textured model section instance.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct ModelMaterial {
    /// Lighting, fog and alpha-test constants uploaded to the shader.
    #[uniform(0)]
    uniform: ModelUniform,

    /// Section diffuse texture; untextured sections bind the white fallback.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// Baked lightmap page; unlightmapped sections bind the white fallback.
    #[texture(3)]
    #[sampler(4)]
    lightmap: Handle<Image>,

    /// World material draw-state descriptor used for pipeline specialization.
    state: MaterialDrawState,
}

impl fmt::Debug for ModelMaterial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelMaterial")
            .field("uniform", &self.uniform)
            .field("details", &self)
            .field("state", &self.state)
            .finish()
    }
}

impl ModelMaterial {
    /// Creates a model material from its texture, draw state and uniform values.
    pub(crate) fn new(
        texture: Handle<Image>,
        lightmap: Handle<Image>,
        state: MaterialDrawState,
        uniform: ModelUniform,
    ) -> Self {
        Self {
            uniform,
            texture,
            lightmap,
            state,
        }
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
