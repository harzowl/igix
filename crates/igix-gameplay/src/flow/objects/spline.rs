//! Authored spline path sampling used by elevator travel.

use igix_core::RawPosition;
use igix_mission::{
    OrientationAngles, SplineObjRecord, SplineObjWaypointRecord, clamped_segment_samples,
};

use crate::coords::ObjectPositionExt;

/// Maximum sampled positions emitted for one authored spline segment.
const MAX_SEGMENT_SAMPLES: usize = 20;

/// Distance below which consecutive samples are merged.
const MIN_PIECE_LENGTH: f64 = 1.0e-9;

/// Raw z-up displacement used for spline chords, tangents and piece lengths.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RawOffset {
    /// Offset component along the raw X axis.
    x: f64,

    /// Offset component along the raw Y axis.
    y: f64,

    /// Offset component along the raw Z axis.
    z: f64,
}

/// One sampled position, orientation and cumulative raw path length.
#[derive(Debug, Clone, PartialEq)]
struct PathSample {
    /// Raw z-up position in project units.
    position: RawPosition,

    /// Raw waypoint Euler angles interpolated at this sample.
    orientation: OrientationAngles,

    /// Cumulative raw arc length from the first waypoint.
    distance: f64,
}

/// First and last sampled raw positions used for linear elevator travel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct SplineEndpoints {
    /// Raw z-up position of the first authored waypoint.
    pub(in crate::flow) start: RawPosition,

    /// Raw z-up position of the final authored waypoint.
    pub(in crate::flow) end: RawPosition,
}

/// Sampled authored spline path with floor and endpoint queries.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct SplinePath {
    /// Sampled points in waypoint order.
    samples: Vec<PathSample>,

    /// Cumulative raw length through each authored waypoint.
    waypoint_distances: Vec<f64>,

    /// Raw arc length summed across every sampled segment.
    total_length: f64,
}

impl SplinePath {
    /// Builds one sampled path from an owner spline and ordered waypoints.
    pub(in crate::flow) fn build(
        spline: &SplineObjRecord,
        waypoints: &[&SplineObjWaypointRecord],
    ) -> Option<Self> {
        let first = waypoints.first()?;
        let first_position = first.position.raw();
        let first_orientation = first.orientation;
        let mut samples = vec![PathSample {
            position: first_position,
            orientation: first_orientation,
            distance: 0.0,
        }];
        let mut waypoint_distances = vec![0.0];

        for pair in waypoints.windows(2) {
            let previous = pair[0];
            let current = pair[1];
            let start_distance = samples.last().map_or(0.0, |sample| sample.distance);

            append_segment_samples(&mut samples, spline, previous, current, start_distance);

            let end_distance = samples
                .last()
                .map_or(start_distance, |sample| sample.distance);

            waypoint_distances.push(end_distance);
        }

        let total_length = samples.last().map_or(0.0, |sample| sample.distance);

        Some(Self {
            samples,
            waypoint_distances,
            total_length,
        })
    }

    /// Returns the summed raw arc length across all segments.
    pub(in crate::flow) fn total_length(&self) -> f64 {
        self.total_length
    }

    /// Returns the number of authored waypoints.
    pub(in crate::flow) fn waypoint_count(&self) -> usize {
        self.waypoint_distances.len()
    }

    /// Returns the cumulative raw length through one waypoint index.
    pub(in crate::flow) fn waypoint_distance(&self, index: usize) -> Option<f64> {
        self.waypoint_distances.get(index).copied()
    }

    /// Returns the first and last raw endpoints for linear elevator travel.
    pub(in crate::flow) fn endpoints(&self) -> Option<SplineEndpoints> {
        let first = self.samples.first()?;
        let last = self.samples.last()?;

        Some(SplineEndpoints {
            start: first.position,
            end: last.position,
        })
    }

    /// Returns the interpolated raw position at one path distance.
    pub(in crate::flow) fn sample_position(&self, distance: f64) -> Option<RawPosition> {
        self.sample(distance).map(|sample| sample.position)
    }

    /// Returns the interpolated raw orientation at one path distance.
    pub(in crate::flow) fn sample_orientation(&self, distance: f64) -> Option<OrientationAngles> {
        self.sample(distance).map(|sample| sample.orientation)
    }

    /// Finds and interpolates one sample at a clamped path distance.
    fn sample(&self, distance: f64) -> Option<PathSample> {
        let first = self.samples.first()?;
        let last = self.samples.last()?;

        if !distance.is_finite() || distance <= 0.0 || self.total_length <= MIN_PIECE_LENGTH {
            return Some(first.clone());
        }

        if distance >= self.total_length {
            let mut end = last.clone();

            end.distance = distance;

            return Some(end);
        }

        for pair in self.samples.windows(2) {
            let start = &pair[0];
            let end = &pair[1];

            if distance <= end.distance {
                let span = end.distance - start.distance;
                let fraction = if span <= MIN_PIECE_LENGTH {
                    0.0
                } else {
                    ((distance - start.distance) / span).clamp(0.0, 1.0)
                };

                return Some(interpolate_sample(start, end, fraction));
            }
        }

        Some(last.clone())
    }
}

/// Appends sampled points for one waypoint segment.
fn append_segment_samples(
    samples: &mut Vec<PathSample>,
    spline: &SplineObjRecord,
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
    start_distance: f64,
) {
    let start = previous.position.raw();
    let end = current.position.raw();
    let chord = subtract(end, start);
    let chord_length = length(chord);
    let count = clamped_segment_samples(spline, current, MAX_SEGMENT_SAMPLES);
    let straight = segment_is_straight(spline, previous, current, chord_length);
    let tangent_start = block_tangent(previous.orientation, chord_length);
    let tangent_end = block_tangent(current.orientation, chord_length);

    for step in 1..=count {
        let fraction = step as f64 / count as f64;
        let position = if straight {
            add(start, scale(chord, fraction))
        } else {
            hermite_position(start, end, tangent_start, tangent_end, fraction)
        };
        let orientation =
            interpolate_orientation(previous.orientation, current.orientation, fraction);
        let previous_position = samples.last().map_or(start, |sample| sample.position);
        let piece_length = length(subtract(position, previous_position));
        let distance = if step == count {
            start_distance + length(subtract(position, start))
        } else {
            samples
                .last()
                .map_or(start_distance, |sample| sample.distance)
                + piece_length
        };

        if piece_length <= MIN_PIECE_LENGTH && step < count {
            continue;
        }

        samples.push(PathSample {
            position,
            orientation,
            distance,
        });
    }
}

/// Reports whether one spline segment uses linear rather than Hermite sampling.
fn segment_is_straight(
    spline: &SplineObjRecord,
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
    chord_length: f64,
) -> bool {
    spline.linear_segments
        || spline.snap_length
        || previous.align
        || current.align
        || chord_length <= MIN_PIECE_LENGTH
}

/// Computes the forward tangent offset from raw Euler angles.
fn block_tangent(angles: OrientationAngles, length: f64) -> RawOffset {
    let (sin_c, cos_c) = f64::from(angles.third).sin_cos();
    let (sin_b, cos_b) = f64::from(angles.second).sin_cos();

    RawOffset {
        x: cos_c * cos_b * length,
        y: sin_c * cos_b * length,
        z: -sin_b * length,
    }
}

/// Evaluates one cubic Hermite position on a segment.
fn hermite_position(
    start: RawPosition,
    end: RawPosition,
    tangent_start: RawOffset,
    tangent_end: RawOffset,
    t: f64,
) -> RawPosition {
    let time_squared = t * t;
    let time_cubed = time_squared * t;
    let weights = [
        2.0 * time_cubed - 3.0 * time_squared + 1.0,
        time_cubed - 2.0 * time_squared + t,
        -2.0 * time_cubed + 3.0 * time_squared,
        time_cubed - time_squared,
    ];

    RawPosition {
        x: start.x * weights[0]
            + tangent_start.x * weights[1]
            + end.x * weights[2]
            + tangent_end.x * weights[3],
        y: start.y * weights[0]
            + tangent_start.y * weights[1]
            + end.y * weights[2]
            + tangent_end.y * weights[3],
        z: start.z * weights[0]
            + tangent_start.z * weights[1]
            + end.z * weights[2]
            + tangent_end.z * weights[3],
    }
}

/// Linearly interpolates two raw Euler angle triples.
fn interpolate_orientation(
    start: OrientationAngles,
    end: OrientationAngles,
    t: f64,
) -> OrientationAngles {
    let t = t as f32;

    OrientationAngles {
        first: start.first + (end.first - start.first) * t,
        second: start.second + (end.second - start.second) * t,
        third: start.third + (end.third - start.third) * t,
    }
}

/// Interpolates position and orientation between two path samples.
fn interpolate_sample(start: &PathSample, end: &PathSample, fraction: f64) -> PathSample {
    let orientation = interpolate_orientation(start.orientation, end.orientation, fraction);

    PathSample {
        position: add(
            start.position,
            scale(subtract(end.position, start.position), fraction),
        ),
        orientation,
        distance: start.distance + (end.distance - start.distance) * fraction,
    }
}

/// Adds one raw offset to a raw position component-wise.
fn add(position: RawPosition, offset: RawOffset) -> RawPosition {
    RawPosition {
        x: position.x + offset.x,
        y: position.y + offset.y,
        z: position.z + offset.z,
    }
}

/// Subtracts the second raw position from the first.
fn subtract(left: RawPosition, right: RawPosition) -> RawOffset {
    RawOffset {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

/// Scales one raw offset by a factor.
fn scale(offset: RawOffset, factor: f64) -> RawOffset {
    RawOffset {
        x: offset.x * factor,
        y: offset.y * factor,
        z: offset.z * factor,
    }
}

/// Returns the Euclidean length of one raw offset.
fn length(offset: RawOffset) -> f64 {
    (offset.x * offset.x + offset.y * offset.y + offset.z * offset.z).sqrt()
}
