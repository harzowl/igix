//! Shared empty triangle-list mesh constructor for transient host effects.

use bevy::asset::RenderAssetUsages;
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
