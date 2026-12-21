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
    /// Packs normalized RGBA channels for one mesh vertex attribute.
    pub(crate) const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Converts 8-bit display-space RGB and explicit alpha into normalized components.
    pub(crate) fn from_rgba8_alpha(colour: igix_core::Rgba8, alpha: f32) -> Self {
        Self {
            red: f32::from(colour.red) / 255.0,
            green: f32::from(colour.green) / 255.0,
            blue: f32::from(colour.blue) / 255.0,
            alpha,
        }
    }

    /// Converts 8-bit display-space channels into normalized float components.
    #[cfg(test)]
    pub(crate) fn from_rgba8(colour: igix_core::Rgba8) -> Self {
        Self::from_rgba8_alpha(colour, f32::from(colour.alpha) / 255.0)
    }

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

pub use igix_core::UvRect as EffectUvRect;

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

    /// Transparent phase sort bias without changing depth comparison.
    sort_bias: f32,

    /// Explicit retail blend mode applied during pipeline specialization.
    blend_mode: EffectBlendMode,
}

/// Default transparent sort bias for effect materials.
const DEFAULT_SORT_BIAS: f32 = 0.0;

#[bon::bon]
impl EffectMaterial {
    /// Builds an unlit effect material.
    ///
    /// UVs default to the full texture and transparent phase sort bias defaults to zero.
    #[must_use]
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn unlit(
        texture: Handle<Image>,
        tint: EffectTint,
        blend_mode: EffectBlendMode,

        #[builder(default = EffectUvRect::FULL)] uv_rect: igix_core::UvRect,

        #[builder(default = DEFAULT_SORT_BIAS)] sort_bias: f32,
    ) -> Self {
        let base_color = Vec4::new(tint.red, tint.green, tint.blue, tint.alpha);
        let uv_extent = Vec4::new(
            uv_rect.min_u,
            uv_rect.min_v,
            uv_rect.max_u - uv_rect.min_u,
            uv_rect.max_v - uv_rect.min_v,
        );
        let premultiply = if blend_mode.premultiplies_rgb() {
            1.0
        } else {
            0.0
        };

        Self {
            uniform: EffectUniform {
                base_color,
                uv_rect: uv_extent,
                params: Vec4::new(premultiply, RESERVED_ZERO, RESERVED_ZERO, RESERVED_ZERO),
            },
            texture,
            sort_bias,
            blend_mode,
        }
    }

    /// Sets the transparent phase sort bias without changing depth comparison.
    pub fn set_sort_bias(&mut self, sort_bias: f32) {
        self.sort_bias = sort_bias;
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
