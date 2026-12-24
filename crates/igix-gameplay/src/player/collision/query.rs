//! Segment-triangle intersection and spatial volume filtering.

use std::collections::BTreeSet;

use crate::player::types::WorldVector;

use super::{CollisionBox, CollisionTriangle, CollisionVolume, SurfaceHit, WALL_NORMAL_LIMIT};

/// Determinant and barycentric tolerance for segment-triangle tests.
const INTERSECTION_EPSILON: f64 = 1.0e-9;

impl CollisionVolume {
    /// Builds one bounded volume from a triangle list, or `None` when empty.
    pub(super) fn bounded(triangles: Vec<CollisionTriangle>, tag: Option<u32>) -> Option<Self> {
        let first = *triangles.first()?;
        let mut min = first.first;
        let mut max = first.first;

        for triangle in &triangles {
            for corner in [triangle.first, triangle.second, triangle.third] {
                min.x = min.x.min(corner.x);
                min.y = min.y.min(corner.y);
                min.z = min.z.min(corner.z);
                max.x = max.x.max(corner.x);
                max.y = max.y.max(corner.y);
                max.z = max.z.max(corner.z);
            }
        }

        Some(Self {
            min,
            max,
            triangles,
            tag,
        })
    }
}

impl SurfaceHit {
    /// Finds the nearest segment hit across all volumes overlapping the segment.
    pub(super) fn nearest(
        volumes: &[CollisionVolume],
        start: WorldVector,
        end: WorldVector,
        wall_only: bool,
        disabled_tags: &BTreeSet<u32>,
    ) -> Option<Self> {
        let bounds = segment_bounds(start, end);
        let mut best: Option<Self> = None;

        for volume in volumes {
            if !volume_in_query(volume, &bounds, disabled_tags) {
                continue;
            }

            for triangle in &volume.triangles {
                let Some(mut hit) = intersect_segment(start, end, triangle, wall_only) else {
                    continue;
                };
                hit.object_tag = volume.tag;

                if best.is_none_or(|current| hit.distance < current.distance) {
                    best = Some(hit);
                }
            }
        }

        best
    }
}

/// Reports whether any volume contains a blocking segment hit.
pub(super) fn blocks(
    volumes: &[CollisionVolume],
    start: WorldVector,
    end: WorldVector,
    wall_only: bool,
    disabled_tags: &BTreeSet<u32>,
) -> bool {
    let bounds = segment_bounds(start, end);

    for volume in volumes {
        if !volume_in_query(volume, &bounds, disabled_tags) {
            continue;
        }

        for triangle in &volume.triangles {
            if intersect_segment(start, end, triangle, wall_only).is_some() {
                return true;
            }
        }
    }

    false
}

/// Reports whether one collision volume overlaps a query and is not disabled.
fn volume_in_query(
    volume: &CollisionVolume,
    bounds: &SegmentBounds,
    disabled_tags: &BTreeSet<u32>,
) -> bool {
    !volume.tag.is_some_and(|tag| disabled_tags.contains(&tag))
        && bounds_overlap(volume.min, volume.max, bounds.min, bounds.max)
}

/// Axis-aligned world-space bounds enclosing one query segment.
struct SegmentBounds {
    /// Minimum corner coordinate along each world axis.
    min: WorldVector,

    /// Maximum corner coordinate along each world axis.
    max: WorldVector,
}

/// Builds the axis-aligned bounds of one segment.
fn segment_bounds(start: WorldVector, end: WorldVector) -> SegmentBounds {
    let min = WorldVector::new(start.x.min(end.x), start.y.min(end.y), start.z.min(end.z));
    let max = WorldVector::new(start.x.max(end.x), start.y.max(end.y), start.z.max(end.z));

    SegmentBounds { min, max }
}

/// Checks two inclusive axis-aligned bounds for overlap.
fn bounds_overlap(
    first_min: WorldVector,
    first_max: WorldVector,
    second_min: WorldVector,
    second_max: WorldVector,
) -> bool {
    first_min.x <= second_max.x
        && first_max.x >= second_min.x
        && first_min.y <= second_max.y
        && first_max.y >= second_min.y
        && first_min.z <= second_max.z
        && first_max.z >= second_min.z
}

/// Intersects one segment with a triangle and filters wall-like normals.
fn intersect_segment(
    start: WorldVector,
    end: WorldVector,
    triangle: &CollisionTriangle,
    wall_only: bool,
) -> Option<SurfaceHit> {
    let direction = end.minus(start);
    let collision_edge_one = triangle.second.minus(triangle.first);
    let collision_edge_two = triangle.third.minus(triangle.first);
    let perpendicular = direction.cross(collision_edge_two);
    let determinant = collision_edge_one.dot(perpendicular);

    if determinant.abs() < INTERSECTION_EPSILON {
        return None;
    }

    let inverse = 1.0 / determinant;
    let distance = start.minus(triangle.first);
    let u = distance.dot(perpendicular) * inverse;

    if !(-INTERSECTION_EPSILON..=1.0 + INTERSECTION_EPSILON).contains(&u) {
        return None;
    }

    let cross = distance.cross(collision_edge_one);
    let v = direction.dot(cross) * inverse;

    if v < -INTERSECTION_EPSILON || u + v > 1.0 + INTERSECTION_EPSILON {
        return None;
    }

    let parameter = collision_edge_two.dot(cross) * inverse;

    if parameter < -INTERSECTION_EPSILON || parameter > 1.0 + INTERSECTION_EPSILON {
        return None;
    }

    let normal = orient_normal(triangle, wall_only, direction)?;
    let parameter = parameter.clamp(0.0, 1.0);

    Some(SurfaceHit {
        point: start.offset_by(direction.scale(parameter)),
        normal,
        distance: parameter * direction.length(),
        material: triangle.material,
        object_tag: None,
    })
}

/// Computes and filters one triangle normal for generic or wall-only queries.
fn orient_normal(
    triangle: &CollisionTriangle,
    wall_only: bool,
    ray_direction: WorldVector,
) -> Option<WorldVector> {
    let collision_edge_one = triangle.second.minus(triangle.first);
    let collision_edge_two = triangle.third.minus(triangle.first);
    let mut normal = collision_edge_one.cross(collision_edge_two).normalized();

    // Recovered world rays report the normal on the side the ray crosses from.
    if normal.dot(ray_direction) > 0.0 {
        normal = normal.scale(-1.0);
    }

    if !wall_only {
        return Some(normal);
    }

    if normal.y.abs() >= WALL_NORMAL_LIMIT {
        return None;
    }

    let horizontal = WorldVector::horizontal(normal.x, normal.z);

    if horizontal.length() <= f64::EPSILON {
        return None;
    }

    Some(horizontal.normalized())
}

impl CollisionBox {
    /// Converts one box into twelve outward-oriented triangles.
    pub(super) fn triangles(self) -> Vec<CollisionTriangle> {
        let min = self.min;
        let max = self.max;
        let corners = [
            WorldVector::new(min.x, min.y, min.z),
            WorldVector::new(max.x, min.y, min.z),
            WorldVector::new(max.x, max.y, min.z),
            WorldVector::new(min.x, max.y, min.z),
            WorldVector::new(min.x, min.y, max.z),
            WorldVector::new(max.x, min.y, max.z),
            WorldVector::new(max.x, max.y, max.z),
            WorldVector::new(min.x, max.y, max.z),
        ];
        let faces = [
            (0, 2, 1),
            (0, 3, 2),
            (4, 5, 6),
            (4, 6, 7),
            (0, 1, 5),
            (0, 5, 4),
            (2, 3, 7),
            (2, 7, 6),
            (0, 4, 7),
            (0, 7, 3),
            (1, 2, 6),
            (1, 6, 5),
        ];

        faces
            .into_iter()
            .map(|(first, second, third)| {
                CollisionTriangle::new(corners[first], corners[second], corners[third])
            })
            .collect()
    }
}
