//! Ordered spline-waypoint lookup shared by world and gameplay runtimes.

use std::collections::HashMap;

use crate::{MissionData, ObjectPosition, SplineObjRecord, SplineObjWaypointRecord, TaskTree};

/// Returns the ordered waypoint children of one `SplineObj` raw task index.
#[must_use]
pub fn ordered_spline_waypoints<'a>(
    mission: &'a MissionData,
    tree: &TaskTree,
    spline_raw_index: usize,
) -> Vec<&'a SplineObjWaypointRecord> {
    let waypoints: HashMap<usize, &SplineObjWaypointRecord> = mission
        .spline_waypoints
        .iter()
        .map(|waypoint| (waypoint.header.raw_task_index, waypoint))
        .collect();

    tree.children(spline_raw_index)
        .iter()
        .filter_map(|index| waypoints.get(index).copied())
        .collect()
}

/// Clamps one waypoint's requested samples against a spline matrix budget.
#[must_use]
pub fn clamped_segment_samples(
    spline: &SplineObjRecord,
    waypoint: &SplineObjWaypointRecord,
    limit: usize,
) -> usize {
    let budget = limit.max(1);
    let matrices = usize::try_from(spline.matrices_per_segment.max(1))
        .unwrap_or(1)
        .clamp(1, budget);
    let areas = usize::try_from(waypoint.sample_count).unwrap_or(1).max(1);

    areas.min(matrices).clamp(1, budget)
}

/// Converts one authored object position into raw coordinate components.
#[must_use]
pub fn object_position_point(position: ObjectPosition) -> [f64; 3] {
    [
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
    ]
}

/// Resolves two waypoint positions into endpoints, chord vector and chord length.
#[must_use]
pub fn spline_segment_chord(
    previous: &SplineObjWaypointRecord,
    current: &SplineObjWaypointRecord,
) -> ([f64; 3], [f64; 3], [f64; 3], f64) {
    let start = object_position_point(previous.position);
    let end = object_position_point(current.position);
    let mut chord = [0.0; 3];

    for axis in 0..3 {
        chord[axis] = end[axis] - start[axis];
    }

    let chord_length = chord.iter().map(|value| value * value).sum::<f64>().sqrt();

    (start, end, chord, chord_length)
}
