//! Railroad polyline sampling, waypoint frames and sphere crossings.

use igix_mission::{
    SplineObjRecord, SplineObjWaypointRecord, clamped_segment_samples, object_position_point,
    spline_segment_chord,
};

use super::super::raw_position;
use super::super::spline_math::{
    RawVector, SplineFrame, add, dot, hermite_sample, length, raw_vector, scale, subtract,
};
use super::rail::MIN_POLYLINE_PIECE;

/// Maximum per-segment polynomial samples accepted from railroad waypoints.
const MAX_RAIL_SAMPLES: usize = 20;

/// Radius-distance tolerance for coupler sphere crossings.
const COUPLER_TOLERANCE: f64 = 1.0e-7;

/// Appends sampled points for one waypoint pair to the polyline.
pub(super) fn append_segment(
    points: &mut Vec<RawVector>,
    cumulative: &mut Vec<f64>,
    spline: &SplineObjRecord,
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
    start_frame: SplineFrame,
    end_frame: SplineFrame,
) {
    let segment = spline_segment_chord(previous, current);
    let start = raw_vector(segment.start.x, segment.start.y, segment.start.z);
    let end = raw_vector(segment.end.x, segment.end.y, segment.end.z);
    let chord = raw_vector(segment.chord.x, segment.chord.y, segment.chord.z);
    let chord_length = segment.chord_length;
    let straight = spline.snap_length || current.align;
    let count = if straight {
        1
    } else {
        clamped_segment_samples(spline, current, MAX_RAIL_SAMPLES)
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
            .position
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

    let raw_position = object_position_point(waypoint.position);
    let position = RawVector {
        x: raw_position.x,
        y: raw_position.y,
        z: raw_position.z,
    };
    let mut direction = RawVector::default();

    if index > 0 {
        let raw_previous = object_position_point(waypoints[index - 1].position);
        let previous = RawVector {
            x: raw_previous.x,
            y: raw_previous.y,
            z: raw_previous.z,
        };

        direction = add(direction, subtract(position, previous));
    }

    if let Some(next) = waypoints.get(index + 1) {
        let raw_next = object_position_point(next.position);
        let next = RawVector {
            x: raw_next.x,
            y: raw_next.y,
            z: raw_next.z,
        };

        direction = add(direction, subtract(next, position));
    }

    if length(direction) <= MIN_POLYLINE_PIECE {
        direction = RawVector::X_AXIS;
    }

    SplineFrame::from_forward(direction, RawVector::Z_AXIS)
}

/// Solves the first uniform sphere crossing on one straight polyline piece.
pub(super) fn sphere_crossing_fraction(
    from: RawVector,
    start: RawVector,
    delta: RawVector,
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
