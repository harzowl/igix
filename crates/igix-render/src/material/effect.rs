//! Fixed-function effect material policy for cards, decals, tracers and weather.

use bevy::math::Vec4;
use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
use igix_mission::ColorRgb;

use super::prelude::*;
use crate::material::pipeline::set_pipeline_blend;
use crate::shader::EFFECT_SHADER;

/// Reserved zero padding for effect uniform vectors.
const RESERVED_ZERO: f32 = 0.0;

/// Blend state selected by an authored smoke fade mode or effect role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectBlendMode {
    /// Normal source-alpha blending with constant RGB and alpha fade.
    Alpha,

    /// Additive source-alpha/one blending with RGB scaled by particle life.
    Additive,

    /// Darkening zero-source/inverse-source-color blending.
    Darkening,
}

impl EffectBlendMode {
    /// Returns the fixed blend state matching the recovered retail primitive pipeline.
    #[must_use]
    pub(crate) fn blend_state(self) -> BlendState {
        match self {
            Self::Alpha => BlendState::ALPHA_BLENDING,
            Self::Additive => BlendState {
                color: additive_component(BlendFactor::SrcAlpha, BlendFactor::One),
                alpha: BlendComponent::OVER,
            },
            Self::Darkening => BlendState {
                color: additive_component(BlendFactor::Zero, BlendFactor::OneMinusSrc),
                alpha: additive_component(BlendFactor::Zero, BlendFactor::One),
            },
        }
    }

    /// Reports whether the fragment shader premultiplies RGB by alpha for this blend.
    #[must_use]
    fn premultiplies_rgb(self) -> bool {
        matches!(self, Self::Darkening)
    }
}

/// Builds one additive blend component with the supplied source and destination factors.
const fn additive_component(src_factor: BlendFactor, dst_factor: BlendFactor) -> BlendComponent {
    BlendComponent {
        src_factor,
        dst_factor,
        operation: BlendOperation::Add,
    }
}

/// Display-space effect tint and opacity stored on one material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectTint {
    /// Red channel in 0..=1.
    pub red: f32,

    /// Green channel in 0..=1.
    pub green: f32,

    /// Blue channel in 0..=1.
    pub blue: f32,

    /// Opacity multiplier in 0..=1.
    pub alpha: f32,
}

impl EffectTint {
    /// Builds one display-space tint from authored RGB colour and alpha.
    ///
    /// Every channel and the opacity multiplier are clamped to `0..=1` so
    /// mixed authored values stay inside the shader's expected display range.
    #[must_use]
    pub fn from_colour(colour: ColorRgb, alpha: f32) -> Self {
        Self {
            red: colour.red.clamp(0.0, 1.0),
            green: colour.green.clamp(0.0, 1.0),
            blue: colour.blue.clamp(0.0, 1.0),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }
}

/// Normalized frame rectangle sampled by an effect material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectUvRect {
    /// Left edge in atlas coordinates.
    pub min_u: f32,

    /// Top edge in atlas coordinates.
    pub min_v: f32,

    /// Right edge in atlas coordinates.
    pub max_u: f32,

    /// Bottom edge in atlas coordinates.
    pub max_v: f32,
}

impl EffectUvRect {
    /// Full-texture coordinates used by decals, tracers and weather.
    pub const FULL: Self = Self {
        min_u: 0.0,
        min_v: 0.0,
        max_u: 1.0,
        max_v: 1.0,
    };
}

/// Uniform block consumed by the unlit effect fragment shader.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct EffectUniform {
    /// Display-space RGB tint and alpha multiplier.
    pub base_color: Vec4,

    /// Atlas rectangle packed as minimum U/V and U/V extent.
    pub uv_rect: Vec4,

    /// Darkening premultiplication flag in X with reserved fields.
    pub params: Vec4,
}

/// Pipeline specialization data selecting one effect blend state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EffectPipelineKey {
    /// Blend state chosen by the effect role or smoke fade mode.
    pub(crate) blend_mode: EffectBlendMode,
}

impl From<&EffectMaterial> for EffectPipelineKey {
    fn from(material: &EffectMaterial) -> Self {
        Self {
            blend_mode: material.blend_mode,
        }
    }
}

/// Material asset for unlit textured effect cards, decals, tracers and weather.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(EffectPipelineKey)]
pub struct EffectMaterial {
    /// Display-space tint, atlas rectangle and shader mode flags.
    #[uniform(0)]
    uniform: EffectUniform,

    /// Decoded effect texture, decal page, snow texture or white fallback.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// Explicit retail blend mode applied during pipeline specialization.
    blend_mode: EffectBlendMode,

    /// Transparent phase sort bias without changing depth comparison.
    sort_bias: f32,
}

impl EffectMaterial {
    /// Builds an unlit effect material with full-texture UVs.
    #[must_use]
    pub fn new(texture: Handle<Image>, tint: EffectTint, blend_mode: EffectBlendMode) -> Self {
        let base_color = Vec4::new(tint.red, tint.green, tint.blue, tint.alpha);
        let uv_rect = Vec4::new(
            EffectUvRect::FULL.min_u,
            EffectUvRect::FULL.min_v,
            EffectUvRect::FULL.max_u - EffectUvRect::FULL.min_u,
            EffectUvRect::FULL.max_v - EffectUvRect::FULL.min_v,
        );
        let premultiply = if blend_mode.premultiplies_rgb() {
            1.0
        } else {
            0.0
        };

        Self {
            uniform: EffectUniform {
                base_color,
                uv_rect,
                params: Vec4::new(premultiply, RESERVED_ZERO, RESERVED_ZERO, RESERVED_ZERO),
            },
            texture,
            blend_mode,
            sort_bias: 0.0,
        }
    }

    /// Replaces the sampled UV rectangle for sprite-atlas frames.
    #[must_use]
    pub fn with_uv_rect(mut self, rect: EffectUvRect) -> Self {
        self.uniform.uv_rect = Vec4::new(
            rect.min_u,
            rect.min_v,
            rect.max_u - rect.min_u,
            rect.max_v - rect.min_v,
        );

        self
    }

    /// Sets the transparent phase sort bias without changing depth comparison.
    #[must_use]
    pub fn with_sort_bias(mut self, sort_bias: f32) -> Self {
        self.sort_bias = sort_bias;

        self
    }

    /// Returns the sampled effect texture handle.
    #[must_use]
    pub fn texture(&self) -> &Handle<Image> {
        &self.texture
    }

    /// Returns the authored display-space tint and alpha.
    #[must_use]
    pub fn tint(&self) -> EffectTint {
        EffectTint {
            red: self.uniform.base_color.x,
            green: self.uniform.base_color.y,
            blue: self.uniform.base_color.z,
            alpha: self.uniform.base_color.w,
        }
    }

    /// Returns the normalized sampled frame rectangle.
    #[must_use]
    pub fn uv_rect(&self) -> EffectUvRect {
        let extent = self.uniform.uv_rect;

        EffectUvRect {
            min_u: extent.x,
            min_v: extent.y,
            max_u: extent.x + extent.z,
            max_v: extent.y + extent.w,
        }
    }

    /// Returns the explicit pipeline blend mode.
    #[must_use]
    pub fn blend_mode(&self) -> EffectBlendMode {
        self.blend_mode
    }

    /// Returns the uniform block for split-atlas or blend inspection in tests.
    #[cfg(test)]
    pub(crate) fn uniform(&self) -> &EffectUniform {
        &self.uniform
    }
}

impl_material_trait!(
    EffectMaterial,
    vertex EFFECT_SHADER.into(),
    fragment EFFECT_SHADER.into(),
    depth_bias |material: &EffectMaterial| material.sort_bias,
    alpha |_material: &EffectMaterial| AlphaMode::Blend,
    specialize |descriptor: &mut RenderPipelineDescriptor,
                key: EffectPipelineKey|
                -> Result<(), SpecializedMeshPipelineError> {
        apply_pipeline_state(
            descriptor,
            PipelineStateKey {
                cull_back: false,
                depth_write: false,
            },
        );
        set_pipeline_blend(descriptor, key.blend_mode.blend_state());

        Ok(())
    }
);
