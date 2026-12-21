//! Authored elevator spline travel state and integration.

use igix_core::RawPosition;
use igix_mission::{MissionData, OrientationAngles, TaskTree, ordered_spline_waypoints};

use crate::flow::objects::spline::SplinePath;
use crate::flow::types::ElevatorPose;

use crate::error::GameplayError;
use crate::flow::objects::init::{field_bool, field_float, field_int, field_orientation};

/// Minimum speed used while easing into a target floor.
const MINIMUM_SPEED: f32 = 0.1;

/// Converts elevator speed units to raw path units per 30 Hz tick.
const SPEED_SCALE: f32 = 136.533_34;

/// Raw distance below which movement uses proportional ramping.
const RAMP_THRESHOLD: f32 = 16_384.0;

/// Proportional speed factor inside the ramp window.
const PROPORTIONAL_SCALE: f32 = 0.000_061_035_156;

/// Remaining distance treated as arrival.
const STOP_WINDOW: f32 = 0.001;

/// Elevator traveled-path and speed state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ElevatorState {
    /// Authored spline track when resolved.
    track: Option<SplinePath>,

    /// Whether authored motion uses straight endpoint interpolation.
    linear: bool,

    /// Whether path orientation is forced onto the elevator transform.
    force_orientation: bool,

    /// Current raw path distance.
    position: f32,

    /// Current speed in authored elevator units.
    speed: f32,

    /// Maximum speed in authored elevator units.
    max_speed: f32,

    /// Per-tick speed inertia increment.
    inertia: f32,

    /// Active target floor index.
    target_floor: i32,

    /// Current settled floor index.
    current_floor: i32,

    /// Whether the elevator is moving toward its target.
    moving: bool,

    /// Authored initial orientation angles.
    initial_orientation: OrientationAngles,
}

/// Authored floor request flags read from an elevator's ten `Wanted floor` fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::flow) struct ElevatorWantedFloors {
    /// Whether the first authored floor is requested on this tick.
    pub(in crate::flow) first: bool,

    /// Whether the second authored floor is requested on this tick.
    pub(in crate::flow) second: bool,

    /// Whether the third authored floor is requested on this tick.
    pub(in crate::flow) third: bool,

    /// Whether the fourth authored floor is requested on this tick.
    pub(in crate::flow) fourth: bool,

    /// Whether the fifth authored floor is requested on this tick.
    pub(in crate::flow) fifth: bool,

    /// Whether the sixth authored floor is requested on this tick.
    pub(in crate::flow) sixth: bool,

    /// Whether the seventh authored floor is requested on this tick.
    pub(in crate::flow) seventh: bool,

    /// Whether the eighth authored floor is requested on this tick.
    pub(in crate::flow) eighth: bool,

    /// Whether the ninth authored floor is requested on this tick.
    pub(in crate::flow) ninth: bool,

    /// Whether the tenth authored floor is requested on this tick.
    pub(in crate::flow) tenth: bool,
}

/// Raw pose position and authored orientation for one elevator path distance.
struct ElevatorPoseParts {
    /// Raw z-up position at the current path distance.
    position: RawPosition,

    /// Raw Euler orientation reported with the pose.
    orientation: OrientationAngles,
}

/// Output of advancing one elevator tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct ElevatorStep {
    /// Whether movement started on this tick.
    pub(in crate::flow) start_pulse: bool,

    /// Whether movement stopped on this tick.
    pub(in crate::flow) stop_pulse: bool,

    /// Updated target floor index.
    pub(in crate::flow) target_floor: i32,

    /// Updated settled floor index.
    pub(in crate::flow) current_floor: i32,

    /// Whether movement remains active.
    pub(in crate::flow) moving: bool,
}

impl ElevatorState {
    /// Builds elevator behavior from authored mission records.
    pub(in crate::flow) fn from_record(
        mission: &MissionData,
        record: &crate::mission::GameplayTaskRecord,
    ) -> Result<Self, GameplayError> {
        let track_id = field_int(record, "SplineObj taskid")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "SplineObj taskid"))?;
        let track = build_track(mission, track_id);
        let max_speed = field_float(record, "Max speed")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Max speed"))?;
        let inertia = field_float(record, "Speed inertia")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Speed inertia"))?;
        let requested = field_float(record, "Pos")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Pos"))?;
        let total = track
            .as_ref()
            .map_or(0.0, |path| path.total_length() as f32);
        let position = if total > 0.0 {
            requested.clamp(0.0, total)
        } else {
            0.0
        };
        let linear = field_bool(record, "Linear")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Linear"))?;
        let force_orientation = field_bool(record, "Force orientation")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Force orientation"))?;
        let initial_orientation = field_orientation(record, "Orientation")
            .ok_or_else(|| GameplayError::missing_field(record, "Elevator", "Orientation"))?;

        Ok(Self {
            track,
            linear,
            force_orientation,
            position,
            speed: 0.0,
            max_speed: max_speed.max(0.0),
            inertia: inertia.max(0.0),
            target_floor: 0,
            current_floor: 0,
            moving: false,
            initial_orientation,
        })
    }

    /// Returns the number of authored floor waypoints.
    pub(in crate::flow) fn floor_count(&self) -> usize {
        self.track.as_ref().map_or(0, SplinePath::waypoint_count)
    }

    /// Advances elevator motion for one 30 Hz logic tick.
    pub(in crate::flow) fn step(
        &mut self,
        can_start: bool,
        wanted_floors: &ElevatorWantedFloors,
        floor_up: bool,
        floor_down: bool,
    ) -> ElevatorStep {
        let mut start_pulse = false;
        let mut stop_pulse = false;

        if !self.moving
            && can_start
            && let Some(requested) = self.requested_floor(wanted_floors, floor_up, floor_down)
        {
            self.target_floor = requested;

            if self.target_distance().abs() > STOP_WINDOW {
                self.moving = true;
                self.speed = 0.0;
                start_pulse = true;
            }
        }

        if self.moving {
            stop_pulse = self.integrate_motion();
        }

        ElevatorStep {
            start_pulse,
            stop_pulse,
            target_floor: self.target_floor,
            current_floor: self.current_floor,
            moving: self.moving,
        }
    }

    /// Resolves a requested floor from script expressions or up/down pulses.
    fn requested_floor(
        &self,
        wanted_floors: &ElevatorWantedFloors,
        floor_up: bool,
        floor_down: bool,
    ) -> Option<i32> {
        let count = self.floor_count() as i32;

        if count <= 0 {
            return None;
        }

        let flags = [
            wanted_floors.first,
            wanted_floors.second,
            wanted_floors.third,
            wanted_floors.fourth,
            wanted_floors.fifth,
            wanted_floors.sixth,
            wanted_floors.seventh,
            wanted_floors.eighth,
            wanted_floors.ninth,
            wanted_floors.tenth,
        ];

        for (index, wanted) in flags.into_iter().enumerate() {
            if wanted && (index as i32) < count {
                return Some(index as i32);
            }
        }

        let delta = i32::from(floor_up) - i32::from(floor_down);

        if delta == 0 {
            return None;
        }

        let next = (self.current_floor + delta).clamp(0, count - 1);

        Some(next)
    }

    /// Applies the recovered speed ramp and advances path position.
    fn integrate_motion(&mut self) -> bool {
        let target = self.target_position();

        if target == self.position {
            self.moving = false;

            return false;
        }

        let delta = target - self.position;
        let abs_delta = delta.abs();
        self.update_speed(abs_delta);

        let step = self.speed * SPEED_SCALE;
        let next = if delta > STOP_WINDOW {
            (self.position + step).min(target)
        } else if delta < -STOP_WINDOW {
            (self.position - step).max(target)
        } else {
            target
        };

        self.position = next;

        if (target - self.position).abs() <= STOP_WINDOW {
            self.position = target;
            self.speed = 0.0;
            self.moving = false;
            self.current_floor = self.target_floor;

            return true;
        }

        false
    }

    /// Updates current speed units using the recovered ramp and inertia rules.
    fn update_speed(&mut self, abs_delta: f32) {
        if abs_delta < RAMP_THRESHOLD {
            self.speed = (abs_delta * self.max_speed * PROPORTIONAL_SCALE).max(MINIMUM_SPEED);
        } else if self.speed < self.max_speed {
            self.speed = (self.speed + self.inertia).min(self.max_speed);
        } else if self.speed > self.max_speed {
            self.speed = (self.speed - self.inertia).max(self.max_speed);
        }
    }

    /// Returns the current target floor raw path position.
    fn target_position(&self) -> f32 {
        self.track
            .as_ref()
            .and_then(|path| path.waypoint_distance(self.target_floor.max(0) as usize))
            .map_or(self.position, |distance| distance as f32)
    }

    /// Returns signed raw distance from the current position to the target.
    fn target_distance(&self) -> f32 {
        self.target_position() - self.position
    }

    /// Builds the current render-local pose snapshot.
    pub(in crate::flow) fn pose(
        &self,
        task_id: i32,
        rebase: impl Fn(RawPosition) -> crate::player::WorldVector,
    ) -> ElevatorPose {
        let parts = self.pose_parts();

        ElevatorPose {
            task_id,
            track_position: self.position,
            target_floor: self.target_floor,
            current_floor: self.current_floor,
            moving: self.moving,
            position: rebase(parts.position),
            orientation: parts.orientation,
        }
    }

    /// Computes raw position and orientation at the current path distance.
    fn pose_parts(&self) -> ElevatorPoseParts {
        let Some(track) = &self.track else {
            return ElevatorPoseParts {
                position: RawPosition::ZERO,
                orientation: self.initial_orientation,
            };
        };

        if self.linear {
            return self.linear_pose(track);
        }

        let position = track
            .sample_position(f64::from(self.position))
            .unwrap_or(RawPosition::ZERO);
        let orientation = if self.force_orientation {
            track
                .sample_orientation(f64::from(self.position))
                .unwrap_or(self.initial_orientation)
        } else {
            self.initial_orientation
        };

        ElevatorPoseParts {
            position,
            orientation,
        }
    }

    /// Computes straight endpoint interpolation for authored linear elevators.
    fn linear_pose(&self, track: &SplinePath) -> ElevatorPoseParts {
        let Some(endpoints) = track.endpoints() else {
            return ElevatorPoseParts {
                position: RawPosition::ZERO,
                orientation: self.initial_orientation,
            };
        };
        let total = track.total_length();
        let fraction = if total > 0.0 {
            (f64::from(self.position) / total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let position = RawPosition {
            x: endpoints.start.x + (endpoints.end.x - endpoints.start.x) * fraction,
            y: endpoints.start.y + (endpoints.end.y - endpoints.start.y) * fraction,
            z: endpoints.start.z + (endpoints.end.z - endpoints.start.z) * fraction,
        };

        ElevatorPoseParts {
            position,
            orientation: self.initial_orientation,
        }
    }
}

/// Resolves one elevator SplineObj task into an ordered sampled path.
fn build_track(mission: &MissionData, spline_task_id: i32) -> Option<SplinePath> {
    let spline = mission
        .effect_state
        .spline_objects
        .iter()
        .find(|spline| spline.header.task_id == spline_task_id)?;
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let ordered = ordered_spline_waypoints(mission, &tree, spline.header.raw_task_index);

    SplinePath::build(spline, &ordered)
}
