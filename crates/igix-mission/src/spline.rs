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
        .effect_state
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

/// Raw z-up spline position in project coordinate units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplinePoint {
    /// X coordinate in raw project units.
    pub x: f64,

    /// Y coordinate in raw project units.
    pub y: f64,

    /// Z coordinate in raw project units.
    pub z: f64,
}

/// Raw displacement between two spline positions in project coordinate units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplineChord {
    /// X displacement from segment start to end.
    pub x: f64,

    /// Y displacement from segment start to end.
    pub y: f64,

    /// Z displacement from segment start to end.
    pub z: f64,
}

/// Resolved endpoints, displacement and length of one spline segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplineSegmentChord {
    /// Position of the previous waypoint in raw project units.
    pub start: SplinePoint,

    /// Position of the current waypoint in raw project units.
    pub end: SplinePoint,

    /// Displacement vector from start to end in raw project units.
    pub chord: SplineChord,

    /// Euclidean chord length in raw project units.
    pub chord_length: f64,
}

impl SplinePoint {
    /// Converts one authored object position into a raw spline point.
    #[must_use]
    pub fn from_position(position: ObjectPosition) -> Self {
        let x = f64::from(position.x);
        let y = f64::from(position.y);
        let z = f64::from(position.z);

        Self { x, y, z }
    }
}

impl SplineSegmentChord {
    /// Resolves two waypoint positions into endpoints, chord vector and chord length.
    #[must_use]
    pub fn from_waypoints(
        previous: &SplineObjWaypointRecord,
        current: &SplineObjWaypointRecord,
    ) -> Self {
        let start = SplinePoint::from_position(previous.position);
        let end = SplinePoint::from_position(current.position);
        let chord = SplineChord {
            x: end.x - start.x,
            y: end.y - start.y,
            z: end.z - start.z,
        };
        let chord_length = (chord.x * chord.x + chord.y * chord.y + chord.z * chord.z).sqrt();

        Self {
            start,
            end,
            chord,
            chord_length,
        }
    }
}
