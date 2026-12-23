//! Shared empty triangle-list mesh constructor for transient host effects.

use bevy::asset::RenderAssetUsages;
use bevy::math::Vec2;
use bevy::mesh::Mesh;
use bevy::render::render_resource::PrimitiveTopology;

/// Creates an empty mesh with the requested primitive topology.
fn empty_mesh(topology: PrimitiveTopology) -> Mesh {
    Mesh::new(topology, RenderAssetUsages::default())
}

/// Creates an empty triangle-list mesh with default render asset usage.
#[must_use]
pub(crate) fn empty_triangle_mesh() -> Mesh {
    empty_mesh(PrimitiveTopology::TriangleList)
}

/// Creates an empty line-list mesh with default render asset usage.
#[must_use]
pub(crate) fn empty_line_list_mesh() -> Mesh {
    empty_mesh(PrimitiveTopology::LineList)
}

/// Texture coordinates for the four vertices of the shared unit quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct QuadUvCorners {
    /// Vertex UV at U equals zero and V equals zero in quad vertex order.
    pub(crate) min_u_min_v: Vec2,

    /// Vertex UV at U equals one and V equals zero in quad vertex order.
    pub(crate) max_u_min_v: Vec2,

    /// Vertex UV at U equals one and V equals one in quad vertex order.
    pub(crate) max_u_max_v: Vec2,

    /// Vertex UV at U equals zero and V equals one in quad vertex order.
    pub(crate) min_u_max_v: Vec2,
}

impl QuadUvCorners {
    /// Returns the standard counter-clockwise quad UV corners.
    #[must_use]
    pub(crate) const fn standard() -> Self {
        Self {
            min_u_min_v: Vec2::new(0.0, 0.0),
            max_u_min_v: Vec2::new(1.0, 0.0),
            max_u_max_v: Vec2::new(1.0, 1.0),
            min_u_max_v: Vec2::new(0.0, 1.0),
        }
    }
}
