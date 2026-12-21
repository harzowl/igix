//! Shared empty triangle-list mesh constructor for transient host effects.

use bevy::asset::RenderAssetUsages;
use bevy::math::Vec2;
use bevy::mesh::Mesh;
use bevy::render::render_resource::PrimitiveTopology;

/// Creates an empty triangle-list mesh with default render asset usage.
#[must_use]
pub(crate) fn empty_triangle_mesh() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
}

/// Returns the standard counter-clockwise quad UV corners.
#[must_use]
pub(crate) const fn quad_uvs() -> [Vec2; 4] {
    [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ]
}
