//! Raw terrain vertex coordinate rotation and normal accumulation.

use igix_core::RawPosition;

use crate::geometry::SceneNormal;
use crate::terrain::mesh::CellTriangle;
use crate::terrain::source::GeometryTriangle;

/// Raw normal accumulator in z-up coordinates.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RawNormal {
    /// X component accumulated from triangle cross products.
    x: f64,

    /// Y component accumulated from triangle cross products.
    y: f64,

    /// Z component accumulated from triangle cross products.
    z: f64,
}

impl RawNormal {
    /// Accumulates raw face normals over valid triangle words.
    pub(super) fn accumulate(
        positions: &[RawPosition],
        triangles: &[GeometryTriangle],
    ) -> Vec<Self> {
        let mut normals = vec![RawNormal::default(); positions.len()];

        for triangle in triangles {
            let indices = CellTriangle {
                first: usize::from(triangle.first),
                second: usize::from(triangle.second),
                third: usize::from(triangle.third),
            };

            if [indices.first, indices.second, indices.third]
                .iter()
                .any(|index| *index >= positions.len())
            {
                continue;
            }

            add_triangle_normal(positions, indices, &mut normals);
        }

        normals
    }

    /// Converts one raw z-up normal into a normalized engine-space normal.
    pub(super) fn to_scene_normal(self) -> SceneNormal {
        SceneNormal {
            x: self.x as f32,
            y: self.z as f32,
            z: -self.y as f32,
        }
        .normalized()
    }
}

impl RotatedCoordinates {
    /// Rotates packed raw X/Y deltas by the recovered three-bit orientation flags.
    pub(super) fn rotate(mut x: f64, mut y: f64, flags: u8) -> Self {
        if (flags & 4) != 0 {
            x = -x;
        }

        if (flags & 1) == 0 {
            if (flags & 2) != 0 {
                x = -x;
                y = -y;
            }
        } else if (flags & 2) == 0 {
            let temporary = y;

            y = x;
            x = -temporary;
        } else {
            let temporary = y;

            y = -x;
            x = temporary;
        }

        Self { x, y }
    }
}

/// Rotated packed raw X/Y delta coordinates.
pub(super) struct RotatedCoordinates {
    /// Rotated raw X delta.
    pub(super) x: f64,

    /// Rotated raw Y delta.
    pub(super) y: f64,
}

/// Adds one triangle cross product to its three vertex normals.
pub(super) fn add_triangle_normal(
    positions: &[RawPosition],
    indices: CellTriangle,
    normals: &mut [RawNormal],
) {
    let first = positions[indices.first];
    let second = positions[indices.second];
    let third = positions[indices.third];
    let edge_one = subtract(second, first);
    let edge_two = subtract(third, first);
    let mut normal = RawNormal {
        x: edge_one.y * edge_two.z - edge_one.z * edge_two.y,
        y: edge_one.z * edge_two.x - edge_one.x * edge_two.z,
        z: edge_one.x * edge_two.y - edge_one.y * edge_two.x,
    };

    if normal.z < 0.0 {
        normal.x = -normal.x;
        normal.y = -normal.y;
        normal.z = -normal.z;
    }

    for index in [indices.first, indices.second, indices.third] {
        normals[index].x += normal.x;
        normals[index].y += normal.y;
        normals[index].z += normal.z;
    }
}

/// Subtracts two raw positions for edge vector computation.
pub(in crate::terrain::mesh) fn subtract(right: RawPosition, left: RawPosition) -> RawPosition {
    RawPosition {
        x: right.x - left.x,
        y: right.y - left.y,
        z: right.z - left.z,
    }
}
