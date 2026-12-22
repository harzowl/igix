//! Runtime train consist data and fixed-step rail travel sampling.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::TrainRecord;

use crate::geometry::{SceneRotation, SceneTransform, rebase_engine};

use super::rail::RailPath;
use super::{TrainGeometry, place::PlacedCar};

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

/// Mutable per-consist travel state integrated on the 30 Hz simulation tick.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrainTravelState {
    /// Current scalar distance along the railroad polylines.
    pub(crate) track_position: f32,

    /// Previous tick scalar distance used for render interpolation.
    pub(crate) previous_track_position: f32,

    /// Current throttle fraction.
    pub(crate) throttle: f32,

    /// Authored target throttle held across sentinel keyframes.
    pub(crate) target_throttle: f32,

    /// Last observed AnimTask running state.
    pub(crate) was_running: bool,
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

    /// Creates initial train travel state from the authored lead placement.
    pub(crate) fn initial_travel_state(&self) -> TrainTravelState {
        let throttle = self.original_thrust.clamp(0.0, 1.0);

        TrainTravelState {
            track_position: self.track_position,
            previous_track_position: self.track_position,
            throttle,
            target_throttle: throttle,
            was_running: false,
        }
    }

    /// Advances one fixed 30 Hz train simulation tick from one AnimTask thrust target.
    pub(crate) fn step_travel(
        &self,
        state: &mut TrainTravelState,
        running: bool,
        target: Option<f32>,
    ) {
        if !running {
            state.was_running = false;
            state.previous_track_position = state.track_position;

            return;
        }

        if !state.was_running {
            state.track_position = self.track_position;
            state.previous_track_position = self.track_position;
            state.throttle = self.original_thrust.clamp(0.0, 1.0);
            state.target_throttle = state.throttle;
            state.was_running = true;

            return;
        }

        state.previous_track_position = state.track_position;

        if let Some(target) = target {
            state.target_throttle = target.clamp(0.0, 1.0);
        }

        if state.throttle < state.target_throttle {
            state.throttle = (state.throttle + self.thrust_step).min(state.target_throttle);
        } else if state.throttle > state.target_throttle {
            state.throttle = (state.throttle - self.thrust_step).max(state.target_throttle);
        }

        let speed_raw_per_tick = self.max_speed * state.throttle * 37.925_926_f32;

        if self.flip_direction {
            state.track_position -= speed_raw_per_tick;
        } else {
            state.track_position += speed_raw_per_tick;
        }
    }

    /// Samples every car transform at one mutable travel state.
    pub(crate) fn sample_state(&self, state: &TrainTravelState) -> Vec<TrainCarSample> {
        self.sample_state_interpolated(state, 1.0)
    }

    /// Samples every car transform interpolated between the last two fixed ticks.
    pub(crate) fn sample_state_interpolated(
        &self,
        state: &TrainTravelState,
        alpha: f32,
    ) -> Vec<TrainCarSample> {
        let alpha = alpha.clamp(0.0, 1.0);
        let track_position = state.previous_track_position
            + (state.track_position - state.previous_track_position) * alpha;

        self.sample_at_track_position(track_position)
    }

    /// Samples every car transform one fixed tick behind the interpolated render clock.
    pub(crate) fn sample_state_lagged(
        &self,
        state: &TrainTravelState,
        alpha: f32,
    ) -> Vec<TrainCarSample> {
        let alpha = alpha.clamp(0.0, 1.0);
        let step = state.track_position - state.previous_track_position;
        let track_position = state.previous_track_position + step * (alpha - 1.0);

        self.sample_at_track_position(track_position)
    }

    /// Samples every car transform at one scalar track position.
    fn sample_at_track_position(&self, track_position: f32) -> Vec<TrainCarSample> {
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
