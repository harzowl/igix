//! Railroad polyline sampling, waypoint frames and sphere crossings.

use igix_mission::{ObjectPosition, SplineObjRecord, SplineObjWaypointRecord};

use super::super::raw_position;
use super::super::spline_math::{SplineFrame, add, dot, hermite_sample, length, scale, subtract};
use super::rail::MIN_POLYLINE_PIECE;

/// Maximum per-segment polynomial samples accepted from railroad waypoints.
const MAX_RAIL_SAMPLES: usize = 20;

/// Radius-distance tolerance for coupler sphere crossings.
const COUPLER_TOLERANCE: f64 = 1.0e-7;

/// Appends sampled points for one waypoint pair to the polyline.
pub(super) fn append_segment(
    points: &mut Vec<[f64; 3]>,
    cumulative: &mut Vec<f64>,
    spline: &SplineObjRecord,
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
    start_frame: SplineFrame,
    end_frame: SplineFrame,
) {
    let start = object_point(previous.position);
    let end = object_point(current.position);
    let chord = subtract(end, start);
    let chord_length = length(chord);
    let straight = spline.snap_length || current.align;
    let count = if straight {
        1
    } else {
        rail_sample_count(spline, current)
    };
    let tangent_start = scale(start_frame.forward(), chord_length);
    let tangent_end = scale(end_frame.forward(), chord_length);

    for step in 1..=count {
        let sample = if straight {
            add(start, scale(chord, step as f64 / count as f64))
        } else if step == count {
            end
        } else {
            hermite_sample(
                raw_position(previous.position),
                raw_position(current.position),
                tangent_start,
                tangent_end,
                step as f64 / count as f64,
            )
            .0
        };
        let previous_point = *points.last().expect("rail polyline has a start point");
        let piece_length = length(subtract(sample, previous_point));

        if piece_length <= MIN_POLYLINE_PIECE {
            continue;
        }

        let total = cumulative.last().copied().unwrap_or(0.0) + piece_length;

        points.push(sample);
        cumulative.push(total);
    }
}

/// Resolves one waypoint's frame, rebuilding automatic tangent frames when enabled.
pub(super) fn waypoint_frame(
    spline: &SplineObjRecord,
    waypoints: &[&SplineObjWaypointRecord],
    index: usize,
    waypoint: &SplineObjWaypointRecord,
) -> SplineFrame {
    let automatic =
        !spline.snap_length && (spline.automatic_orientation || waypoint.automatic_orientation);

    if !automatic {
        return SplineFrame::from_angles(waypoint.orientation);
    }

    let position = object_point(waypoint.position);
    let mut direction = [0.0; 3];

    if index > 0 {
        direction = add(
            direction,
            subtract(position, object_point(waypoints[index - 1].position)),
        );
    }

    if let Some(next) = waypoints.get(index + 1) {
        direction = add(direction, subtract(object_point(next.position), position));
    }

    if length(direction) <= MIN_POLYLINE_PIECE {
        direction = [1.0, 0.0, 0.0];
    }

    SplineFrame::from_forward(direction, [0.0, 0.0, 1.0])
}

/// Clamps the waypoint sample request against the spline's matrix budget.
fn rail_sample_count(spline: &SplineObjRecord, waypoint: &SplineObjWaypointRecord) -> usize {
    let matrices = usize::try_from(spline.matrices_per_segment.max(1))
        .unwrap_or(1)
        .clamp(1, MAX_RAIL_SAMPLES);
    let areas = usize::try_from(waypoint.sample_count).unwrap_or(1).max(1);

    areas.min(matrices).clamp(1, MAX_RAIL_SAMPLES)
}

/// Solves the first uniform sphere crossing on one straight polyline piece.
pub(super) fn sphere_crossing_fraction(
    from: [f64; 3],
    start: [f64; 3],
    delta: [f64; 3],
    distance: f64,
    minimum: f64,
    maximum: f64,
    forward: bool,
) -> Option<f64> {
    let origin = subtract(start, from);
    let quadratic = dot(delta, delta);
    let linear = 2.0 * dot(origin, delta);
    let constant = dot(origin, origin) - distance * distance;

    if quadratic <= 1.0e-18 {
        return None;
    }

    let discriminant = linear * linear - 4.0 * quadratic * constant;

    if discriminant < 0.0 {
        return None;
    }

    let root = discriminant.sqrt();
    let first = (-linear - root) / (2.0 * quadratic);
    let second = (-linear + root) / (2.0 * quadratic);
    let (low, high) = if first <= second {
        (first, second)
    } else {
        (second, first)
    };
    let candidates = if forward { [low, high] } else { [high, low] };

    for candidate in candidates {
        if candidate >= minimum - COUPLER_TOLERANCE && candidate <= maximum + COUPLER_TOLERANCE {
            return Some(candidate.clamp(minimum, maximum));
        }
    }

    None
}

/// Linearly interpolates a crossing fraction when quadratic arithmetic is degenerate.
pub(super) fn linear_fraction(
    edge_distance: f64,
    distance: f64,
    minimum: f64,
    maximum: f64,
    forward: bool,
) -> f64 {
    if edge_distance <= distance || edge_distance <= COUPLER_TOLERANCE {
        return if forward { maximum } else { minimum };
    }

    let ratio = (distance / edge_distance).clamp(0.0, 1.0);

    if forward {
        minimum + (maximum - minimum) * ratio
    } else {
        maximum * (1.0 - ratio)
    }
}

/// Converts one mission object position into raw f64 coordinates.
fn object_point(position: ObjectPosition) -> [f64; 3] {
    [
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
    ]
}
