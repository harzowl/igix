//! Initial static `Train` placement along its linked `SplineObj` railroad.

mod place;
mod plan;
mod rail;
mod sampling;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use igix_core::EnginePosition;
use igix_mission::{MissionData, SplineObjRecord, SplineObjWaypointRecord, TaskTree, TrainRecord};

use super::spline_math::RawVector;
use super::{StaticObjectInstance, usable_model};
use crate::model::{ModelMesh, PlacementKind};

use place::PlacedCar;
pub(crate) use plan::{TrainConsistPlan, TrainTravelState};
use rail::RailPath;

/// Coupling distance and model-origin pivot fraction measured from `MVTX` anchors.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
            .model_state
            .trains
            .iter()
            .map(|train| (train.header.raw_task_index, train))
            .collect();
        let splines_by_id = mission
            .effect_state
            .spline_objects
            .iter()
            .filter(|spline| spline.header.task_id >= 0)
            .map(|spline| (spline.header.task_id, spline.header.raw_task_index))
            .collect();
        let splines = mission
            .effect_state
            .spline_objects
            .iter()
            .map(|spline| (spline.header.raw_task_index, spline))
            .collect();
        let waypoints = mission
            .effect_state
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
            .children(spline_index)
            .iter()
            .filter_map(|child| self.waypoints.get(child).copied())
            .collect();

        RailPath::build(spline, &ordered)
    }

    /// Reports whether one raw task is a child carriage of another train.
    fn has_train_parent(&self, tree: &TaskTree, raw_task_index: usize) -> bool {
        tree.parent(raw_task_index)
            .is_some_and(|parent| self.trains.contains_key(&parent))
    }
}

/// Static train placements paired with runtime consist plans.
pub(crate) struct TrainInstances {
    /// Static placement records for every car in consist order.
    pub(crate) instances: Vec<StaticObjectInstance>,

    /// Runtime plans for each lead train consist.
    pub(crate) plans: Vec<TrainConsistPlan>,
}

impl TrainInstances {
    /// Collects static train placements and runtime consist plans.
    pub(crate) fn collect(
        mission: &MissionData,
        geometry: &HashMap<String, TrainGeometry>,
        origin_engine: EnginePosition,
    ) -> Self {
        let tree = TaskTree::build(&mission.world_state.raw_tasks);
        let lookup = TrainLookup::new(mission);
        let mut paths: HashMap<i32, Option<RailPath>> = HashMap::new();
        let mut instances = Vec::new();
        let mut plans = Vec::new();

        for train in &mission.model_state.trains {
            if !usable_model(&train.parameters.model)
                || lookup.has_train_parent(&tree, train.header.raw_task_index)
            {
                continue;
            }

            let path = paths
                .entry(train.parameters.railroad_task_id)
                .or_insert_with(|| lookup.rail_path(&tree, train.parameters.railroad_task_id))
                .as_ref();

            if let Some(path) = path {
                let context = ConsistContext {
                    lookup: &lookup,
                    tree: &tree,
                    path,
                    geometry,
                };

                append_consist(train, &context, origin_engine, &mut instances, &mut plans);
            }
        }

        Self { instances, plans }
    }
}

/// Shared lookup references used while appending one train consist.
struct ConsistContext<'a, 'b> {
    /// Mission train and spline lookup tables.
    lookup: &'a TrainLookup<'b>,

    /// Mission task tree.
    tree: &'a TaskTree,

    /// Sampled railroad path for this consist.
    path: &'a RailPath,

    /// Measured train geometry keyed by model stem.
    geometry: &'a HashMap<String, TrainGeometry>,
}

/// Appends every placed car and runtime plan of one lead train's consist.
fn append_consist(
    lead: &TrainRecord,
    context: &ConsistContext<'_, '_>,
    origin_engine: EnginePosition,
    instances: &mut Vec<StaticObjectInstance>,
    plans: &mut Vec<TrainConsistPlan>,
) {
    let mut consist = Vec::new();

    collect_consist(
        lead.header.raw_task_index,
        context.lookup,
        context.tree,
        &mut consist,
    );

    let steps: Vec<f64> = consist
        .iter()
        .map(|car| signed_step(lead, car, context.geometry))
        .collect();
    let Some(couplers) = context
        .path
        .walk_couplers(lead.parameters.track_position, &steps)
    else {
        return;
    };

    push_car_instances(&consist, &couplers, context.geometry, instances);

    let geometries: Vec<TrainGeometry> = consist
        .iter()
        .map(|car| measured_geometry(car, context.geometry))
        .collect();

    plans.push(TrainConsistPlan::new(
        lead,
        &consist,
        context.path.clone(),
        steps,
        geometries,
        origin_engine,
    ));
}

/// Appends one static model instance for each car in a placed consist.
fn push_car_instances(
    consist: &[TrainRecord],
    couplers: &[RawVector],
    geometry: &HashMap<String, TrainGeometry>,
    instances: &mut Vec<StaticObjectInstance>,
) {
    for (index, car) in consist.iter().enumerate() {
        let car_geometry = measured_geometry(car, geometry);
        let placed = PlacedCar::from_couplers(
            couplers[index],
            couplers[index + 1],
            car_geometry.pivot_fraction,
            car.parameters.displacement_x,
            car.parameters.displacement_y,
        );

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Train,
            raw_task_index: car.header.raw_task_index,
            model_name: car.parameters.model.clone(),
            position: igix_mission::ObjectPosition {
                x: placed.position.x as f32,
                y: placed.position.y as f32,
                z: placed.position.z as f32,
            },
            orientation: placed.orientation,
        });
    }
}

/// Returns one car's measured geometry or zero defaults when absent.
fn measured_geometry(
    car: &TrainRecord,
    geometry: &HashMap<String, TrainGeometry>,
) -> TrainGeometry {
    geometry
        .get(&car.parameters.model.to_ascii_uppercase())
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

    if lead.parameters.flip_direction {
        length
    } else {
        -length
    }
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

    {
        for &child in tree.children(raw_task_index) {
            if lookup.trains.contains_key(&child) {
                collect_consist(child, lookup, tree, consist);
            }
        }
    }
}
