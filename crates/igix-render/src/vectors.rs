//! Renderer-owned uniform vector helpers for the shared shader conventions.

use bevy::math::{Vec3, Vec4};

/// Creates a horizontal vector with zero vertical component.
pub(crate) fn vec3_horizontal(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// Packs an RGB colour into a uniform vector with zero alpha.
pub(crate) fn vec4_rgb(red: f32, green: f32, blue: f32) -> Vec4 {
    Vec4::new(red, green, blue, 0.0)
}

/// Packs two leading components with zero padding.
pub(crate) fn vec4_xy(first: f32, second: f32) -> Vec4 {
    Vec4::new(first, second, 0.0, 0.0)
}

/// Packs three leading components with zero padding.
pub(crate) fn vec4_xyz(x: f32, y: f32, z: f32) -> Vec4 {
    Vec4::new(x, y, z, 0.0)
}

/// Packs one leading component with zero padding.
pub(crate) fn vec4_x(x: f32) -> Vec4 {
    Vec4::new(x, 0.0, 0.0, 0.0)
}

/// Packs a perspective projection tangent and aspect ratio.
pub(crate) fn vec4_projection(tan_half_fov_y: f32, aspect: f32) -> Vec4 {
    Vec4::new(tan_half_fov_y, aspect, 0.0, 0.0)
}

/// Packs one cloud layer's scale, wrapped UV offsets and opacity.
pub(crate) fn vec4_layer(scale: f32, offset_u: f32, offset_v: f32, alpha: f32) -> Vec4 {
    Vec4::new(scale, offset_u, offset_v, alpha)
}

/// Packs the model lightmap enable flag and default channel state.
pub(crate) fn vec4_lightmap(enabled: bool) -> Vec4 {
    Vec4::new(if enabled { 1.0 } else { 0.0 }, 1.0, 0.0, 0.0)
}
