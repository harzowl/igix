//! Unit tests for renderer asset conversion, materials, systems and shaders.

mod camera;
mod culling;
mod dynamic_scene;
mod effect_art;
pub(crate) mod fixture;
mod fog;
mod image;
mod material;
mod mesh;
mod scene;
mod shaders;
mod spawn;
mod sprite;

/// Returns whether two floating-point values agree within a small tolerance.
pub(crate) fn approx(left: f32, right: f32) -> bool {
    (left - right).abs() < 1.0e-3
}
