//! Axis-aligned collision volumes and three-height swept player movement.

use super::types::WorldVector;

/// Axis-aligned world collision box in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionBox {
    /// Minimum X/Y/Z corner.
    pub min: WorldVector,

    /// Maximum X/Y/Z corner.
    pub max: WorldVector,
}

impl CollisionBox {
    /// Reports whether a world point lies inside the box expanded by `radius`.
    pub(crate) fn contains(self, point: WorldVector, radius: f64) -> bool {
        point.x >= self.min.x - radius
            && point.x <= self.max.x + radius
            && point.y >= self.min.y
            && point.y <= self.max.y
            && point.z >= self.min.z - radius
            && point.z <= self.max.z + radius
    }
}

/// Moves a body with collision response, step-up and three-height sweep checks.
pub fn move_player(
    position: WorldVector,
    radius: f64,
    height: f64,
    step_height: f64,
    delta: WorldVector,
    boxes: &[CollisionBox],
) -> WorldVector {
    let mut next = position;

    next.x = slide_horizontal(next, radius, height, step_height, delta.x, true, boxes);
    next.z = slide_horizontal(next, radius, height, step_height, delta.z, false, boxes);
    next.y = slide_vertical(next, radius, height, delta.y, boxes);

    if delta.y <= 0.0 {
        next.y = snap_support(next, radius, height, boxes);
    }

    next
}

/// Moves one horizontal axis and attempts a step-up over low obstacles.
fn slide_horizontal(
    position: WorldVector,
    radius: f64,
    height: f64,
    step_height: f64,
    delta: f64,
    is_x: bool,
    boxes: &[CollisionBox],
) -> f64 {
    if delta == 0.0 {
        return if is_x { position.x } else { position.z };
    }

    let candidate = shifted(position, delta, is_x);

    if !blocked_at(candidate, radius, height, boxes) {
        return if is_x { candidate.x } else { candidate.z };
    }

    if let Some(stepped) = step_up(position, candidate, radius, height, step_height, boxes) {
        return if is_x { stepped.x } else { stepped.z };
    }

    if is_x { position.x } else { position.z }
}

/// Finds an obstacle top reachable within the step-up height.
fn step_up(
    position: WorldVector,
    candidate: WorldVector,
    radius: f64,
    height: f64,
    step_height: f64,
    boxes: &[CollisionBox],
) -> Option<WorldVector> {
    let highest = boxes
        .iter()
        .filter(|collision| collision_under(candidate, radius, **collision, position.y))
        .map(|collision| collision.max.y)
        .filter(|top| *top > position.y && *top - position.y <= step_height)
        .fold(position.y, f64::max);
    let lifted = WorldVector::new(candidate.x, highest, candidate.z);

    if highest > position.y && !blocked_at(lifted, radius, height, boxes) {
        Some(lifted)
    } else {
        None
    }
}

/// Reports whether one box can support a point from its horizontal footprint.
fn collision_under(
    candidate: WorldVector,
    radius: f64,
    collision: CollisionBox,
    base_y: f64,
) -> bool {
    let inside_x =
        candidate.x >= collision.min.x - radius && candidate.x <= collision.max.x + radius;
    let inside_z =
        candidate.z >= collision.min.z - radius && candidate.z <= collision.max.z + radius;
    let near_y = collision.max.y >= base_y - 0.1 && collision.max.y <= base_y + 1.8;

    inside_x && inside_z && near_y
}

/// Applies vertical motion with floor/ceiling collision checks.
fn slide_vertical(
    position: WorldVector,
    radius: f64,
    height: f64,
    delta_y: f64,
    boxes: &[CollisionBox],
) -> f64 {
    let candidate = WorldVector::new(position.x, position.y + delta_y, position.z);

    if blocked_at(candidate, radius, height, boxes) {
        position.y
    } else {
        candidate.y
    }
}

/// Keeps feet on nearby box support while allowing free falling off edges.
fn snap_support(position: WorldVector, radius: f64, height: f64, boxes: &[CollisionBox]) -> f64 {
    let mut support = f64::NEG_INFINITY;

    for collision in boxes {
        let inside = position.x >= collision.min.x - radius
            && position.x <= collision.max.x + radius
            && position.z >= collision.min.z - radius
            && position.z <= collision.max.z + radius;

        if inside && collision.max.y <= position.y + 0.01 && collision.max.y >= position.y - 0.25 {
            support = support.max(collision.max.y);
        }
    }

    if support.is_finite()
        && !blocked_at(
            WorldVector::new(position.x, support, position.z),
            radius,
            height,
            boxes,
        )
    {
        support
    } else {
        position.y
    }
}

/// Checks the three sweep heights for overlap with any collision box.
fn blocked_at(position: WorldVector, radius: f64, height: f64, boxes: &[CollisionBox]) -> bool {
    let heights = [0.1_f64, height * 0.5, (height - 0.1).max(0.1)];

    for offset in heights {
        let point = WorldVector::new(position.x, position.y + offset, position.z);

        if boxes
            .iter()
            .any(|collision| collision.contains(point, radius))
        {
            return true;
        }
    }

    false
}

/// Returns a position with one horizontal axis shifted.
fn shifted(position: WorldVector, delta: f64, is_x: bool) -> WorldVector {
    if is_x {
        WorldVector::new(position.x + delta, position.y, position.z)
    } else {
        WorldVector::new(position.x, position.y, position.z + delta)
    }
}
