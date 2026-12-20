//! Raw-space segment-triangle math for terrain collision queries.

use igix_core::RawPosition;

use crate::geometry::SceneDirection;

/// Wall-normal vertical threshold matching retail collision filtering.
const WALL_NORMAL_LIMIT: f32 = 0.1;

/// Segment-triangle determinant tolerance in raw project units.
const INTERSECTION_EPSILON: f64 = 1.0e-9;

/// Intersects one raw segment against one raw triangle.
pub(super) fn intersect_raw_triangle(
    start: RawPosition,
    end: RawPosition,
    first: RawPosition,
    second: RawPosition,
    third: RawPosition,
) -> Option<(f64, RawVector)> {
    let direction = raw_sub(end, start);
    let edge1 = raw_sub(second, first);
    let edge2 = raw_sub(third, first);
    let perpendicular = raw_cross(direction, edge2);
    let determinant = raw_dot(edge1, perpendicular);

    if determinant.abs() < INTERSECTION_EPSILON {
        return None;
    }

    let inverse = 1.0 / determinant;
    let distance = raw_sub(start, first);
    let u = raw_dot(distance, perpendicular) * inverse;

    if !(-INTERSECTION_EPSILON..=1.0 + INTERSECTION_EPSILON).contains(&u) {
        return None;
    }

    let cross = raw_cross(distance, edge1);
    let v = raw_dot(direction, cross) * inverse;

    if v < -INTERSECTION_EPSILON || u + v > 1.0 + INTERSECTION_EPSILON {
        return None;
    }

    let parameter = raw_dot(edge2, cross) * inverse;

    if !(-INTERSECTION_EPSILON..=1.0 + INTERSECTION_EPSILON).contains(&parameter) {
        return None;
    }

    let normal = raw_cross(edge1, edge2);

    Some((parameter.clamp(0.0, 1.0), normal))
}

/// Raw three-component vector used inside terrain intersection math.
#[derive(Debug, Clone, Copy)]
pub(super) struct RawVector {
    /// X component.
    pub(super) x: f64,

    /// Y component.
    pub(super) y: f64,

    /// Z component.
    pub(super) z: f64,
}

/// Subtracts two raw positions.
fn raw_sub(left: RawPosition, right: RawPosition) -> RawVector {
    RawVector {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

/// Returns the dot product of two raw vectors.
fn raw_dot(left: RawVector, right: RawVector) -> f64 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

/// Returns the right-handed cross product of two raw vectors.
fn raw_cross(left: RawVector, right: RawVector) -> RawVector {
    RawVector {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }
}

/// Linearly interpolates one raw position along a segment parameter.
pub(super) fn lerp_raw(start: RawPosition, end: RawPosition, parameter: f64) -> RawPosition {
    RawPosition {
        x: start.x + (end.x - start.x) * parameter,
        y: start.y + (end.y - start.y) * parameter,
        z: start.z + (end.z - start.z) * parameter,
    }
}

/// Converts one raw z-up normal to an engine-space normal with wall filtering.
pub(super) fn convert_normal(raw: RawVector, wall_only: bool) -> Option<SceneDirection> {
    let length = (raw.x * raw.x + raw.y * raw.y + raw.z * raw.z).sqrt();

    if length <= f64::EPSILON {
        return None;
    }

    let mut normal = SceneDirection {
        x: (raw.x / length) as f32,
        y: (raw.z / length) as f32,
        z: (-raw.y / length) as f32,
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
