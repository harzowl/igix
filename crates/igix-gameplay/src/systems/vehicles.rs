//! Scripted vehicle/train kinematics, turret mounts and stationary-gun mounts.

use crate::player::WorldVector;

/// Vehicle or aircraft family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    /// Ground car driven by scripted throttle and suspension.
    Car,

    /// Helicopter driven by rotor/thrust kinematics.
    Helicopter,

    /// Plane driven by forward thrust and lift.
    Plane,

    /// Rail consist following a spline path.
    Train,
}

/// Simple deterministic vehicle body state.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
#[builder(start_fn = new)]
pub struct VehicleBody {
    /// Vehicle family.
    #[builder(start_fn)]
    pub kind: VehicleKind,

    /// World position in metres.
    #[builder(start_fn)]
    pub position: WorldVector,

    /// Facing yaw in degrees.
    #[builder(start_fn)]
    pub yaw_degrees: f64,

    /// Forward speed in metres per second. Defaults to `0.0`.
    #[builder(default)]
    pub speed: f64,

    /// Throttle command in 0..=1. Defaults to `0.0`.
    #[builder(default)]
    pub throttle: f64,

    /// Vertical velocity in metres per second. Defaults to `0.0`.
    #[builder(default)]
    pub vertical_speed: f64,
}

impl VehicleBody {
    /// Advances kinematic motion one 30 Hz tick from scripted controls.
    pub fn step(&mut self, throttle: f64, vertical_throttle: f64) {
        let dt = 1.0 / 30.0;

        self.throttle = throttle.clamp(0.0, 1.0);

        let target_speed = match self.kind {
            VehicleKind::Car => 18.0 * self.throttle,
            VehicleKind::Helicopter | VehicleKind::Plane => 25.0 * self.throttle,
            VehicleKind::Train => 12.0 * self.throttle,
        };

        self.speed += (target_speed - self.speed) * 0.08;
        self.vertical_speed += (vertical_throttle * 4.0 - self.vertical_speed) * 0.1;

        let yaw = self.yaw_degrees.to_radians();
        let forward = WorldVector::horizontal(yaw.sin(), yaw.cos());

        self.position = self
            .position
            .offset_by(forward.scale(self.speed * dt))
            .offset_by(WorldVector::vertical(self.vertical_speed * dt));
    }
}

/// Rail consist placed by arc-length along a polyline spline.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainConsist {
    /// Ordered car positions along the path in metres.
    pub car_positions: Vec<WorldVector>,

    /// Distance along the path for the locomotive leading point.
    pub track_position: f64,

    /// Car spacing in metres.
    pub car_spacing: f64,
}

#[bon::bon]
impl TrainConsist {
    /// Places car positions along a polyline from one track position.
    #[must_use]
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn place(
        path: &[WorldVector],
        track_position: f64,
        car_count: usize,
        spacing: f64,
    ) -> Self {
        let mut car_positions = Vec::with_capacity(car_count);

        for index in 0..car_count {
            let distance = (track_position - spacing * index as f64).max(0.0);

            car_positions.push(point_on_path(path, distance));
        }

        Self {
            car_positions,
            track_position,
            car_spacing: spacing,
        }
    }

    /// Advances the consist and recomputes car placements.
    pub fn advance(&mut self, path: &[WorldVector], delta: f64, car_count: usize) {
        let total = path_length(path);

        self.track_position = (self.track_position + delta).clamp(0.0, total);
        self.car_positions =
            Self::place(path, self.track_position, car_count, self.car_spacing).car_positions;
    }
}

/// Finds a point at arc-length `distance` along a polyline.
fn point_on_path(path: &[WorldVector], distance: f64) -> WorldVector {
    let mut remaining = distance;

    for pair in path.windows(2) {
        let segment = pair[1].minus(pair[0]);
        let length = segment.length();

        if remaining <= length {
            return pair[0].offset_by(segment.normalized().scale(remaining));
        }

        remaining -= length;
    }

    path.last().copied().unwrap_or(WorldVector::ZERO)
}

/// Sums world-space segment lengths along the polyline path.
fn path_length(path: &[WorldVector]) -> f64 {
    path.windows(2)
        .map(|pair| pair[1].minus(pair[0]).length())
        .sum()
}

/// Aim-limited AI turret or rocket-pod mount.
#[derive(Debug, Clone, PartialEq)]
pub struct TurretMount {
    /// Yaw angle in degrees.
    pub yaw_degrees: f64,

    /// Pitch angle in degrees.
    pub pitch_degrees: f64,

    /// Maximum absolute yaw limit from base orientation.
    pub yaw_limit_degrees: f64,

    /// Maximum upward pitch limit.
    pub max_up_degrees: f64,

    /// Maximum downward pitch limit.
    pub max_down_degrees: f64,

    /// Remaining rounds loaded in the turret mount.
    pub ammo: i32,
}

impl TurretMount {
    /// Turns turret yaw/pitch toward a target while clamping limits.
    pub fn aim_at(&mut self, origin: WorldVector, target: WorldVector) {
        let offset = target.minus(origin);
        let yaw = offset.x.atan2(offset.z).to_degrees();
        let horizontal = offset.horizontal_length();
        let pitch = offset.y.atan2(horizontal).to_degrees();

        self.yaw_degrees = yaw.clamp(-self.yaw_limit_degrees, self.yaw_limit_degrees);
        self.pitch_degrees = pitch.clamp(-self.max_down_degrees, self.max_up_degrees);
    }

    /// Consumes one round and reports fire success.
    pub fn fire(&mut self) -> bool {
        if self.ammo <= 0 {
            return false;
        }

        self.ammo -= 1;

        true
    }
}

/// Loaded pitch and yaw travel limits for one stationary gun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationaryGunLimits {
    /// Minimum downward pitch angle in degrees.
    pub min_pitch_degrees: f64,

    /// Maximum upward pitch angle in degrees.
    pub max_pitch_degrees: f64,

    /// Maximum absolute yaw deviation from the initial gun heading in degrees.
    pub max_sideways_degrees: f64,
}

impl StationaryGunLimits {
    /// Builds validated limits from authored `Max up`, `Max down` and `Max sideways` values.
    #[must_use]
    pub fn from_authored(
        max_up_degrees: f64,
        max_down_degrees: f64,
        max_sideways_degrees: f64,
    ) -> Option<Self> {
        if !max_up_degrees.is_finite()
            || !max_down_degrees.is_finite()
            || !max_sideways_degrees.is_finite()
            || max_sideways_degrees < 0.0
        {
            return None;
        }

        let min_pitch_degrees = if max_down_degrees <= 0.0 {
            max_down_degrees
        } else {
            -max_down_degrees
        };

        if min_pitch_degrees > max_up_degrees {
            return None;
        }

        Some(Self {
            min_pitch_degrees,
            max_pitch_degrees: max_up_degrees,
            max_sideways_degrees: max_sideways_degrees.min(180.0),
        })
    }
}

/// Player stationary-gun mount state with loaded aim limits and fire control.
#[derive(Debug, Clone, PartialEq)]
pub struct StationaryGunMount {
    /// Task id of the mounted gun.
    pub task_id: Option<i32>,

    /// Current aim yaw in degrees.
    pub yaw_degrees: f64,

    /// Current aim pitch in degrees.
    pub pitch_degrees: f64,

    /// Remaining gun rounds.
    pub ammo: i32,

    /// Authored initial yaw in degrees used as the sideways limit anchor.
    base_yaw_degrees: f64,

    /// Loaded pitch and sideways travel limits.
    limits: Option<StationaryGunLimits>,
}

impl StationaryGunMount {
    /// Creates a detached stationary-gun mount state.
    #[must_use]
    pub fn detached() -> Self {
        Self {
            task_id: None,
            yaw_degrees: 0.0,
            pitch_degrees: 0.0,
            ammo: 0,
            base_yaw_degrees: 0.0,
            limits: None,
        }
    }

    /// Attaches the player to one stationary gun task with its loaded limits.
    pub fn attach(
        &mut self,
        task_id: i32,
        ammo: i32,
        yaw_degrees: f64,
        limits: StationaryGunLimits,
    ) {
        if !yaw_degrees.is_finite()
            || !limits.min_pitch_degrees.is_finite()
            || !limits.max_pitch_degrees.is_finite()
            || !limits.max_sideways_degrees.is_finite()
            || limits.min_pitch_degrees > limits.max_pitch_degrees
            || limits.max_sideways_degrees < 0.0
        {
            self.detach();

            return;
        }

        self.task_id = Some(task_id);
        self.ammo = ammo.max(0);
        self.base_yaw_degrees = yaw_degrees.rem_euclid(360.0);
        self.yaw_degrees = self.base_yaw_degrees;
        self.pitch_degrees = 0.0;
        self.limits = Some(limits);
    }

    /// Detaches the player from the gun.
    pub fn detach(&mut self) {
        self.task_id = None;
        self.yaw_degrees = 0.0;
        self.pitch_degrees = 0.0;
        self.ammo = 0;
        self.base_yaw_degrees = 0.0;
        self.limits = None;
    }

    /// Reports whether the player is currently mounted.
    #[must_use]
    pub fn mounted(&self) -> bool {
        self.task_id.is_some()
    }

    /// Returns the loaded limits for the mounted gun, when one is attached.
    #[must_use]
    pub fn limits(&self) -> Option<StationaryGunLimits> {
        self.limits
    }

    /// Aims with look deltas inside the loaded sideways and pitch limits.
    pub fn aim(&mut self, yaw_delta: f64, pitch_delta: f64) {
        if !self.mounted() {
            return;
        }

        let Some(limits) = self.limits else {
            return;
        };

        let yaw_delta = if yaw_delta.is_finite() {
            yaw_delta
        } else {
            0.0
        };
        let pitch_delta = if pitch_delta.is_finite() {
            pitch_delta
        } else {
            0.0
        };
        let current_delta = wrap_degrees(self.yaw_degrees - self.base_yaw_degrees);
        let next_delta = (current_delta + yaw_delta)
            .clamp(-limits.max_sideways_degrees, limits.max_sideways_degrees);

        self.yaw_degrees = (self.base_yaw_degrees + next_delta).rem_euclid(360.0);
        self.pitch_degrees = (self.pitch_degrees + pitch_delta)
            .clamp(limits.min_pitch_degrees, limits.max_pitch_degrees);
    }

    /// Consumes one round when mounted and loaded.
    pub fn fire(&mut self) -> bool {
        if !self.mounted() || self.ammo <= 0 {
            return false;
        }

        self.ammo -= 1;

        true
    }
}

/// Wraps one angle in degrees into `-180..=180`.
fn wrap_degrees(angle: f64) -> f64 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}
