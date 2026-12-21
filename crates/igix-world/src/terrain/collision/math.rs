//! Raw-space segment-triangle math for terrain collision queries.

use igix_core::RawPosition;

use crate::geometry::SceneDirection;
use crate::raw_math::RawVector;

/// Wall-normal vertical threshold matching retail collision filtering.
const WALL_NORMAL_LIMIT: f32 = 0.1;

/// Segment-triangle determinant tolerance in raw project units.
const INTERSECTION_EPSILON: f64 = 1.0e-9;

/// Raw-space intersection parameter and surface normal for one triangle hit.
#[derive(Debug, Clone, Copy)]
pub(super) struct RayTriangleHit {
    /// Clamped segment parameter in `0..=1` at the intersection.
    pub(super) parameter: f64,

    /// Unnormalized triangle normal in raw coordinates.
    pub(super) normal: RawVector,
}

impl RayTriangleHit {
    /// Intersects one raw segment against one raw triangle.
    pub(super) fn intersect(
        start: RawPosition,
        end: RawPosition,
        first: RawPosition,
        second: RawPosition,
        third: RawPosition,
    ) -> Option<Self> {
        let ray_vector = raw_sub(end, start);
        let first_edge = raw_sub(second, first);
        let second_edge = raw_sub(third, first);
        let side_normal = ray_vector.cross(second_edge);
        let denominator = first_edge.dot(side_normal);

        if denominator.abs() < INTERSECTION_EPSILON {
            return None;
        }

        let reciprocal = 1.0 / denominator;
        let offset = raw_sub(start, first);
        let barycentric_u = offset.dot(side_normal) * reciprocal;

        if !(-INTERSECTION_EPSILON..=1.0 + INTERSECTION_EPSILON).contains(&barycentric_u) {
            return None;
        }

        let side = offset.cross(first_edge);
        let barycentric_v = ray_vector.dot(side) * reciprocal;

        if barycentric_v < -INTERSECTION_EPSILON
            || barycentric_u + barycentric_v > 1.0 + INTERSECTION_EPSILON
        {
            return None;
        }

        let parameter = second_edge.dot(side) * reciprocal;

        if !(-INTERSECTION_EPSILON..=1.0 + INTERSECTION_EPSILON).contains(&parameter) {
            return None;
        }

        let normal = first_edge.cross(second_edge);

        Some(Self {
            parameter: parameter.clamp(0.0, 1.0),
            normal,
        })
    }
}

/// Subtracts two raw positions.
fn raw_sub(left: RawPosition, right: RawPosition) -> RawVector {
    RawVector::from_position(left).subtract(RawVector::from_position(right))
}

/// Linearly interpolates one raw position along a segment parameter.
pub(super) fn lerp_raw(start: RawPosition, end: RawPosition, parameter: f64) -> RawPosition {
    RawPosition {
        x: start.x + (end.x - start.x) * parameter,
        y: start.y + (end.y - start.y) * parameter,
        z: start.z + (end.z - start.z) * parameter,
    }
}

impl SceneDirection {
    /// Converts one raw z-up normal to an engine-space normal with wall filtering.
    pub(super) fn from_raw_normal(raw: RawVector, wall_only: bool) -> Option<Self> {
        let magnitude = raw.length();

        if magnitude <= f64::EPSILON {
            return None;
        }

        let mut normal = Self {
            x: (raw.x / magnitude) as f32,
            y: (raw.z / magnitude) as f32,
            z: (-raw.y / magnitude) as f32,
        };

        if !wall_only {
            return Some(normal);
        }

        if normal.y < 0.0 {
            normal.x = -normal.x;
            normal.y = -normal.y;
            normal.z = -normal.z;
        }

        if normal.y >= WALL_NORMAL_LIMIT {
            return None;
        }

        let horizontal_length = normal.x.hypot(normal.z);

        if horizontal_length <= f32::EPSILON {
            return None;
        }

        normal.y = 0.0;
        normal.x /= horizontal_length;
        normal.z /= horizontal_length;

        Some(normal)
    }
}
