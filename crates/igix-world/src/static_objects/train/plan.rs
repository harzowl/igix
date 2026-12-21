//! Runtime train consist data and closed-form rail travel sampling.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::TrainRecord;

use crate::geometry::{SceneRotation, SceneTransform, rebase_engine};

use super::rail::RailPath;
use super::{TrainGeometry, place::PlacedCar};

/// Game simulation ticks per second used to integrate train throttle.
const GAME_TICKS_PER_SECOND: f32 = 100.0;

/// Authored lateral and vertical displacement applied to one rail car.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CarDisplacement {
    /// Lateral offset in metres perpendicular to the car forward axis.
    lateral: f32,

    /// Vertical offset in metres along the car up axis.
    vertical: f32,
}

/// One resolved train consist and its runtime travel state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrainConsistPlan {
    /// Raw task index for each car in consist order.
    raw_task_indices: Vec<usize>,

    /// Signed coupler walk per car.
    steps: Vec<f64>,

    /// Measured coupler geometry per car.
    geometries: Vec<TrainGeometry>,

    /// Authored lateral and vertical displacement per car.
    displacements: Vec<CarDisplacement>,

    /// Initial scalar track position.
    track_position: f32,

    /// Initial throttle fraction.
    original_thrust: f32,

    /// Throttle increment applied each game tick.
    thrust_step: f32,

    /// Maximum speed in task units per game tick.
    max_speed: f32,

    /// Whether the consist travels toward decreasing track positions.
    flip_direction: bool,

    /// Sampled railroad polyline.
    path: RailPath,

    /// Render-local rebasing origin.
    origin_engine: EnginePosition,
}

/// One sampled train car transform at a runtime time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrainCarSample {
    /// Raw task index identifying the car.
    pub raw_task_index: usize,

    /// Sampled render-local transform.
    pub transform: SceneTransform,
}

impl TrainConsistPlan {
    /// Builds one runtime plan from a lead train record and its consist cars.
    pub(super) fn new(
        lead: &TrainRecord,
        cars: &[TrainRecord],
        path: RailPath,
        steps: Vec<f64>,
        geometries: Vec<TrainGeometry>,
        origin_engine: EnginePosition,
    ) -> Self {
        Self {
            raw_task_indices: cars.iter().map(|car| car.header.raw_task_index).collect(),
            steps,
            geometries,
            displacements: cars
                .iter()
                .map(|car| CarDisplacement {
                    lateral: car.parameters.displacement_x,
                    vertical: car.parameters.displacement_y,
                })
                .collect(),
            track_position: lead.parameters.track_position,
            original_thrust: lead.parameters.original_thrust,
            thrust_step: lead.parameters.thrust_step,
            max_speed: lead.parameters.max_speed,
            flip_direction: lead.parameters.flip_direction,
            path,
            origin_engine,
        }
    }

    /// Returns the raw task index for each car in consist order.
    pub(crate) fn raw_task_indices(&self) -> &[usize] {
        &self.raw_task_indices
    }

    /// Computes the lead's scalar track position at a runtime time.
    pub(crate) fn track_position_at(&self, time_seconds: f32) -> f32 {
        if !time_seconds.is_finite() || time_seconds <= 0.0 {
            return self.track_position;
        }

        let distance_units =
            self.max_speed * GAME_TICKS_PER_SECOND * self.throttle_area(time_seconds);
        let signed = if self.flip_direction {
            -distance_units
        } else {
            distance_units
        };

        self.track_position + signed
    }

    /// Integrates throttle over elapsed time with linear thrust ramping to one.
    fn throttle_area(&self, time_seconds: f32) -> f32 {
        let initial = self.original_thrust.clamp(0.0, 1.0);
        let slope = self.thrust_step * GAME_TICKS_PER_SECOND;

        if slope <= 0.0 || initial >= 1.0 {
            return initial * time_seconds;
        }

        let full_time = (1.0 - initial) / slope;

        if time_seconds <= full_time {
            initial * time_seconds + 0.5 * slope * time_seconds * time_seconds
        } else {
            initial * full_time + 0.5 * slope * full_time * full_time + (time_seconds - full_time)
        }
    }

    /// Samples every car transform at a runtime time.
    pub(crate) fn sample(&self, time_seconds: f32) -> Vec<TrainCarSample> {
        let track_position = self.track_position_at(time_seconds);
        let Some(couplers) = self.path.walk_couplers(track_position, &self.steps) else {
            return Vec::new();
        };
        let mut samples = Vec::with_capacity(self.raw_task_indices.len());

        for index in 0..self.raw_task_indices.len() {
            let geometry = self.geometries.get(index).copied().unwrap_or_default();
            let displacement = self
                .displacements
                .get(index)
                .copied()
                .unwrap_or(CarDisplacement {
                    lateral: 0.0,
                    vertical: 0.0,
                });
            let Some(front) = couplers.get(index).copied() else {
                continue;
            };
            let Some(rear) = couplers.get(index + 1).copied() else {
                continue;
            };
            let placed = PlacedCar::from_couplers(
                front,
                rear,
                geometry.pivot_fraction,
                displacement.lateral,
                displacement.vertical,
            );
            let raw = RawPosition {
                x: placed.position.x,
                y: placed.position.y,
                z: placed.position.z,
            };
            let translation = rebase_engine(raw.to_engine(), self.origin_engine);

            samples.push(TrainCarSample {
                raw_task_index: self.raw_task_indices[index],
                transform: SceneTransform {
                    translation,
                    rotation: SceneRotation::from_raw_angles(placed.orientation),
                },
            });
        }

        samples
    }
}
