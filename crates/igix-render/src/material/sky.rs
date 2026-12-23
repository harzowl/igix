//! Sky dome and projected scrolling cloud layer materials.

use bevy::math::{Vec3, Vec4};
use igix_world::{MaterialDrawState, SceneColor, SkyScene};

use super::prelude::*;
use crate::fog::RAW_UNITS_PER_METRE;
use crate::shader::{CLOUD_SHADER, SKY_DOME_SHADER};

/// Terraced near clipping radius in raw z-up units, matching the 0.1 m near plane.
const NEAR_CLIP_RAW_UNITS: f32 = 409.6;

/// Scale converting per-second cloud scroll input into retail update ticks.
const CLOUD_TICK_SCALE: f32 = 30.0;

/// Sky dome draws before clouds, terrain overlays and transparent model sections.
pub(crate) const SKY_DOME_DEPTH_BIAS: f32 = -1_000_000_000.0;

/// Cloud layers draw after the dome and before terrain additive passes.
pub(crate) const CLOUD_DEPTH_BIAS: f32 = -900_000_000.0;

/// Uniform block consumed by the vertex-coloured dome shader.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct SkyUniform {
    /// Display-space dome tint in RGB with unused alpha.
    pub tint: Vec4,
}

impl SkyUniform {
    /// Creates the neutral white tint used by the clear-colour dome.
    pub(crate) fn neutral() -> Self {
        Self {
            tint: Vec4::new(1.0, 1.0, 1.0, 1.0),
        }
    }
}

/// Material asset for the unlit vertex-coloured sky dome.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct SkyDomeMaterial {
    /// Dome tint uploaded to the fragment shader.
    #[uniform(0)]
    uniform: SkyUniform,

    /// World dome draw state used for culling and depth flags.
    state: MaterialDrawState,
}

impl SkyDomeMaterial {
    /// Creates the dome material with a neutral tint and world draw state.
    pub(crate) fn new(state: MaterialDrawState) -> Self {
        Self {
            uniform: SkyUniform::neutral(),
            state,
        }
    }
}

impl_legacy_material!(
    SkyDomeMaterial,
    vertex ShaderRef::Default,
    fragment SKY_DOME_SHADER.into(),
    depth_bias SKY_DOME_DEPTH_BIAS,
    alpha |_material: &SkyDomeMaterial| AlphaMode::Blend
);

/// Uniform block consumed by the projected cloud layer shader.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct CloudUniform {
    /// Normalized camera forward vector.
    pub camera_forward: Vec4,

    /// Normalized camera right vector.
    pub camera_right: Vec4,

    /// Normalized camera up vector.
    pub camera_up: Vec4,

    /// Vertical half-FOV tangent in X and viewport aspect ratio in Y.
    pub projection: Vec4,

    /// Raw level scale, grid scale, near fade distance and unused padding.
    pub sky: Vec4,

    /// Layer UV scale, wrapped offset U/V and opacity.
    pub layer: Vec4,

    /// Display-space cloud tint in RGB.
    pub tint: Vec4,
}

impl CloudUniform {
    /// Updates the camera basis and projection values used for ray construction.
    pub(crate) fn set_camera(
        &mut self,
        forward: Vec3,
        right: Vec3,
        up: Vec3,
        aspect: f32,
        tan_half_fov_y: f32,
    ) {
        self.camera_forward = forward.extend(0.0);
        self.camera_right = right.extend(0.0);
        self.camera_up = up.extend(0.0);
        self.projection = crate::vectors::vec4_projection(tan_half_fov_y, aspect);
    }
}

/// Material asset for one projected scrolling cloud layer.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PipelineStateKey)]
pub(crate) struct CloudMaterial {
    /// Camera, sky plane, layer and tint uniforms.
    #[uniform(0)]
    uniform: CloudUniform,

    /// Decoded cloud layer texture.
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,

    /// Wrapped horizontal scroll offset in UV space.
    scroll_u: f32,

    /// Wrapped vertical scroll offset in UV space.
    scroll_v: f32,

    /// Horizontal scroll speed from the `FlatSkyLayer` task.
    x_speed: f32,

    /// Vertical scroll speed from the `FlatSkyLayer` task.
    y_speed: f32,

    /// Explicit legacy cloud alpha-blend draw state.
    state: MaterialDrawState,
}

impl CloudMaterial {
    /// Creates a cloud material from its texture, uniform and scroll speeds.
    pub(crate) fn new(
        texture: Handle<Image>,
        state: MaterialDrawState,
        uniform: CloudUniform,
        x_speed: f32,
        y_speed: f32,
    ) -> Self {
        Self {
            uniform,
            texture,
            scroll_u: 0.0,
            scroll_v: 0.0,
            x_speed,
            y_speed,
            state,
        }
    }

    /// Returns whether either scroll speed is non-zero.
    pub(crate) fn scrolls(&self) -> bool {
        self.x_speed != 0.0 || self.y_speed != 0.0
    }

    /// Advances wrapped UV offsets for one frame delta and updates the uniform.
    pub(crate) fn advance_scroll(&mut self, delta_secs: f32) {
        if !delta_secs.is_finite() || delta_secs <= 0.0 || !self.scrolls() {
            return;
        }

        let step = delta_secs * CLOUD_TICK_SCALE;
        let next_u = (self.scroll_u + self.x_speed * step).rem_euclid(1.0);
        let next_v = (self.scroll_v + self.y_speed * step).rem_euclid(1.0);

        if next_u == self.scroll_u && next_v == self.scroll_v {
            return;
        }

        self.scroll_u = next_u;
        self.scroll_v = next_v;
        self.uniform.layer.y = next_u;
        self.uniform.layer.z = next_v;
    }

    /// Updates camera basis and aspect values in the cloud uniform.
    pub(crate) fn set_camera(
        &mut self,
        forward: Vec3,
        right: Vec3,
        up: Vec3,
        aspect: f32,
        tan_half_fov_y: f32,
    ) {
        self.uniform
            .set_camera(forward, right, up, aspect, tan_half_fov_y);
    }

    /// Returns the shader uniform for unit-test inspection.
    #[cfg(test)]
    pub(crate) fn uniform(&self) -> &CloudUniform {
        &self.uniform
    }
}

impl_legacy_material!(
    CloudMaterial,
    vertex CLOUD_SHADER.into(),
    fragment CLOUD_SHADER.into(),
    depth_bias CLOUD_DEPTH_BIAS,
    alpha |material: &CloudMaterial| alpha_mode_for(material.state.blend)
);

/// Computes static cloud ray-plane scales and mipmap bias for one sky scene.
pub(crate) fn cloud_sky_params(sky: &SkyScene, mip_bias: f32) -> Vec4 {
    let level_scale = sky.dome_environment.z_position * RAW_UNITS_PER_METRE;
    let grid_scale = sky.dome_environment.distance * RAW_UNITS_PER_METRE;
    let near_factor = sky.dome_environment.fog_amount.clamp(0.0, 1.0);
    let near_distance = grid_scale - (grid_scale - NEAR_CLIP_RAW_UNITS) * near_factor;

    Vec4::new(level_scale, grid_scale, near_distance, mip_bias)
}

/// Converts a display-space scene colour into a clamped RGBA uniform vector.
pub(crate) fn colour_uniform(colour: SceneColor, alpha: f32) -> Vec4 {
    let clamped = colour.clamped();

    Vec4::new(clamped.red, clamped.green, clamped.blue, alpha)
}
