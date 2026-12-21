//! Railroad polyline sampling, waypoint frames and sphere crossings.

use igix_mission::{
    SplineObjRecord, SplineObjWaypointRecord, SplinePoint, SplineSegmentChord,
    clamped_segment_samples,
};

use super::super::raw_position;
use super::super::spline_math::{HermiteSample, RawVector, SplineFrame};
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
    let segment = SplineSegmentChord::from_waypoints(previous, current);
    let chord_length = segment.chord_length;
    let straight = spline.snap_length || current.align;
    let count = if straight {
        1
    } else {
        clamped_segment_samples(spline, current, MAX_RAIL_SAMPLES)
    };
    let geometry = RailSegmentGeometry {
        start: RawVector::new(segment.start.x, segment.start.y, segment.start.z),
        end: RawVector::new(segment.end.x, segment.end.y, segment.end.z),
        chord: RawVector::new(segment.chord.x, segment.chord.y, segment.chord.z),
        tangent_start: start_frame.forward().scale(chord_length),
        tangent_end: end_frame.forward().scale(chord_length),
        straight,
    };

    for step in 1..=count {
        let sample = rail_segment_sample(previous, current, &geometry, step as f64 / count as f64);
        let previous_point = *points.last().expect("rail polyline has a start point");
        let piece_length = sample.subtract(previous_point).length();

        if piece_length <= MIN_POLYLINE_PIECE {
            continue;
        }

        let total = cumulative.last().copied().unwrap_or(0.0) + piece_length;

        points.push(sample);
        cumulative.push(total);
    }
}

/// Precomputed geometry for sampling points along one rail segment chord.
struct RailSegmentGeometry {
    /// Start position of the segment chord.
    start: RawVector,

    /// End position of the segment chord.
    end: RawVector,

    /// Chord displacement vector from start to end.
    chord: RawVector,

    /// Outgoing Hermite tangent at the start position.
    tangent_start: RawVector,

    /// Incoming Hermite tangent at the end position.
    tangent_end: RawVector,

    /// Whether the segment uses linear chord sampling.
    straight: bool,
}

/// Evaluates one rail segment sample at a normalized chord parameter.
fn rail_segment_sample(
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
    geometry: &RailSegmentGeometry,
    parameter: f64,
) -> RawVector {
    if geometry.straight {
        geometry.start.add(geometry.chord.scale(parameter))
    } else if parameter >= 1.0 {
        geometry.end
    } else {
        HermiteSample::evaluate(
            raw_position(previous.position),
            raw_position(current.position),
            geometry.tangent_start,
            geometry.tangent_end,
            parameter,
        )
        .position
    }
}

impl SplineFrame {
    /// Resolves one waypoint's frame, rebuilding automatic tangent frames when enabled.
    pub(super) fn from_waypoint(
        spline: &SplineObjRecord,
        waypoints: &[&SplineObjWaypointRecord],
        index: usize,
        waypoint: &SplineObjWaypointRecord,
    ) -> Self {
        let automatic =
            !spline.snap_length && (spline.automatic_orientation || waypoint.automatic_orientation);

        if !automatic {
            return Self::from_angles(waypoint.orientation);
        }

        let raw_position = SplinePoint::from_position(waypoint.position);
        let position = RawVector {
            x: raw_position.x,
            y: raw_position.y,
            z: raw_position.z,
        };
        let mut direction = RawVector::default();

        if index > 0 {
            let raw_previous = SplinePoint::from_position(waypoints[index - 1].position);
            let previous = RawVector {
                x: raw_previous.x,
                y: raw_previous.y,
                z: raw_previous.z,
            };

            direction = direction.add(position.subtract(previous));
        }

        if let Some(next) = waypoints.get(index + 1) {
            let raw_next = SplinePoint::from_position(next.position);
            let next = RawVector {
                x: raw_next.x,
                y: raw_next.y,
                z: raw_next.z,
            };

            direction = direction.add(next.subtract(position));
        }

        if direction.length() <= MIN_POLYLINE_PIECE {
            direction = RawVector::X_AXIS;
        }

        Self::from_forward(direction, RawVector::Z_AXIS)
    }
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
    let origin = start.subtract(from);
    let quadratic = delta.dot(delta);
    let linear = 2.0 * origin.dot(delta);
    let constant = origin.dot(origin) - distance * distance;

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
