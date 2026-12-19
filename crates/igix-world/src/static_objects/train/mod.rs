//! Initial static `Train` placement along its linked `SplineObj` railroad.

mod place;
mod rail;
mod sampling;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use igix_mission::{MissionData, SplineObjRecord, SplineObjWaypointRecord, TrainRecord};

use super::{StaticObjectInstance, usable_model};
use crate::model::{ModelMesh, PlacementKind};
use crate::task_tree::{TaskTree, build_task_tree};

use place::place_car;
use rail::RailPath;

/// Coupling distance and model-origin pivot fraction measured from `MVTX` anchors.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TrainGeometry {
    /// Full front-to-rear coupler distance in raw model units.
    pub coupling_length: f64,

    /// Model-origin fraction between the front and rear couplers.
    pub pivot_fraction: f64,
}

impl TrainGeometry {
    /// Measures a train mesh from its first two magic anchor vertices.
    ///
    /// Missing magic anchors leave both values zero, matching the zero-length
    /// fallback for an unmeasured car.
    pub(crate) fn from_mesh(mesh: &ModelMesh) -> Self {
        let Some(front) = mesh.magic_vertices.first() else {
            return Self::default();
        };
        let Some(rear) = mesh.magic_vertices.get(1) else {
            return Self::default();
        };
        let front_x = f64::from(front.x) * rail::RAW_UNITS_PER_METRE;
        let rear_x = f64::from(rear.x) * rail::RAW_UNITS_PER_METRE;
        let coupling_length = (front_x - rear_x).abs();
        let pivot_fraction = if coupling_length > f64::EPSILON {
            front_x.abs() / coupling_length
        } else {
            0.0
        };

        Self {
            coupling_length,
            pivot_fraction,
        }
    }
}

/// Indexed mission records needed to resolve train consists and railroads.
struct TrainLookup<'a> {
    /// Train tasks keyed by raw task index.
    trains: HashMap<usize, &'a TrainRecord>,

    /// Spline raw task index keyed by script task id.
    splines_by_id: HashMap<i32, usize>,

    /// Spline records keyed by raw task index.
    splines: HashMap<usize, &'a SplineObjRecord>,

    /// Waypoint records keyed by raw task index.
    waypoints: HashMap<usize, &'a SplineObjWaypointRecord>,
}

impl<'a> TrainLookup<'a> {
    /// Builds every lookup table from one mission.
    fn new(mission: &'a MissionData) -> Self {
        let trains = mission
            .trains
            .iter()
            .map(|train| (train.header.raw_task_index, train))
            .collect();
        let splines_by_id = mission
            .spline_objects
            .iter()
            .filter(|spline| spline.header.task_id >= 0)
            .map(|spline| (spline.header.task_id, spline.header.raw_task_index))
            .collect();
        let splines = mission
            .spline_objects
            .iter()
            .map(|spline| (spline.header.raw_task_index, spline))
            .collect();
        let waypoints = mission
            .spline_waypoints
            .iter()
            .map(|waypoint| (waypoint.header.raw_task_index, waypoint))
            .collect();

        Self {
            trains,
            splines_by_id,
            splines,
            waypoints,
        }
    }

    /// Resolves one railroad script id into its sampled polyline.
    fn rail_path(&self, tree: &TaskTree, railroad_task_id: i32) -> Option<RailPath> {
        let &spline_index = self.splines_by_id.get(&railroad_task_id)?;
        let spline = self.splines.get(&spline_index)?;
        let ordered: Vec<&SplineObjWaypointRecord> = tree
            .children
            .get(spline_index)?
            .iter()
            .filter_map(|child| self.waypoints.get(child).copied())
            .collect();

        RailPath::build(spline, &ordered)
    }

    /// Reports whether one raw task is a child carriage of another train.
    fn has_train_parent(&self, tree: &TaskTree, raw_task_index: usize) -> bool {
        tree.parent[raw_task_index].is_some_and(|parent| self.trains.contains_key(&parent))
    }
}

/// Collects initial static train placements along their linked railroads.
pub(crate) fn collect_train_instances(
    mission: &MissionData,
    geometry: &HashMap<String, TrainGeometry>,
) -> Vec<StaticObjectInstance> {
    let tree = build_task_tree(&mission.raw_tasks);
    let lookup = TrainLookup::new(mission);
    let mut paths: HashMap<i32, Option<RailPath>> = HashMap::new();
    let mut instances = Vec::new();

    for train in &mission.trains {
        if !usable_model(&train.model)
            || lookup.has_train_parent(&tree, train.header.raw_task_index)
        {
            continue;
        }

        let path = paths
            .entry(train.railroad_task_id)
            .or_insert_with(|| lookup.rail_path(&tree, train.railroad_task_id))
            .as_ref();

        if let Some(path) = path {
            append_consist(train, &lookup, &tree, path, geometry, &mut instances);
        }
    }

    instances
}

/// Appends every placed car of one lead train's consist.
fn append_consist(
    lead: &TrainRecord,
    lookup: &TrainLookup<'_>,
    tree: &TaskTree,
    path: &RailPath,
    geometry: &HashMap<String, TrainGeometry>,
    instances: &mut Vec<StaticObjectInstance>,
) {
    let mut consist = Vec::new();

    collect_consist(lead.header.raw_task_index, lookup, tree, &mut consist);

    let steps: Vec<f64> = consist
        .iter()
        .map(|car| signed_step(lead, car, geometry))
        .collect();
    let Some(couplers) = path.walk_couplers(lead.track_position, &steps) else {
        return;
    };

    for (index, car) in consist.iter().enumerate() {
        let car_geometry = measured_geometry(car, geometry);
        let (position, orientation) = place_car(
            couplers[index],
            couplers[index + 1],
            car_geometry.pivot_fraction,
            car.displacement_x,
            car.displacement_y,
        );

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Train,
            raw_task_index: car.header.raw_task_index,
            model_name: car.model.clone(),
            position: igix_mission::ObjectPosition {
                x: position[0] as f32,
                y: position[1] as f32,
                z: position[2] as f32,
            },
            orientation,
        });
    }
}

/// Returns one car's measured geometry or zero defaults when absent.
fn measured_geometry(
    car: &TrainRecord,
    geometry: &HashMap<String, TrainGeometry>,
) -> TrainGeometry {
    geometry
        .get(&car.model.to_ascii_uppercase())
        .copied()
        .unwrap_or_default()
}

/// Applies the lead train's flip direction to one car's coupling distance.
fn signed_step(
    lead: &TrainRecord,
    car: &TrainRecord,
    geometry: &HashMap<String, TrainGeometry>,
) -> f64 {
    let length = measured_geometry(car, geometry).coupling_length;

    if lead.flip_direction { length } else { -length }
}

/// Walks a lead train followed by its child carriages in argument order.
fn collect_consist(
    raw_task_index: usize,
    lookup: &TrainLookup<'_>,
    tree: &TaskTree,
    consist: &mut Vec<TrainRecord>,
) {
    let Some(train) = lookup.trains.get(&raw_task_index).copied() else {
        return;
    };

    consist.push(train.clone());

    if let Some(children) = tree.children.get(raw_task_index) {
        for &child in children {
            if lookup.trains.contains_key(&child) {
                collect_consist(child, lookup, tree, consist);
            }
        }
    }
}
