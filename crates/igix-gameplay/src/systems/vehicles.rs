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
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleBody {
    /// Vehicle family.
    pub kind: VehicleKind,

    /// World position in metres.
    pub position: WorldVector,

    /// Facing yaw in degrees.
    pub yaw_degrees: f64,

    /// Forward speed in metres per second.
    pub speed: f64,

    /// Throttle command in 0..=1.
    pub throttle: f64,

    /// Vertical velocity in metres per second.
    pub vertical_speed: f64,
}

impl VehicleBody {
    /// Creates a stationary vehicle body.
    #[must_use]
    pub fn new(kind: VehicleKind, position: WorldVector, yaw_degrees: f64) -> Self {
        Self {
            kind,
            position,
            yaw_degrees,
            speed: 0.0,
            throttle: 0.0,
            vertical_speed: 0.0,
        }
    }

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
        let forward = WorldVector::new(yaw.sin(), 0.0, yaw.cos());

        self.position = self
            .position
            .offset_by(forward.scale(self.speed * dt))
            .offset_by(WorldVector::new(0.0, self.vertical_speed * dt, 0.0));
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

impl TrainConsist {
    /// Places car positions along a polyline from one track position.
    #[must_use]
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

    path.last()
        .copied()
        .unwrap_or_else(|| WorldVector::new(0.0, 0.0, 0.0))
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

/// Player stationary-gun mount state with mount/detach and fire control.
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

    /// Recoil offset accumulated from firing.
    pub recoil: f64,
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
            recoil: 0.0,
        }
    }

    /// Attaches the player to one stationary gun task.
    pub fn attach(&mut self, task_id: i32, ammo: i32, yaw_degrees: f64) {
        self.task_id = Some(task_id);
        self.ammo = ammo;
        self.yaw_degrees = yaw_degrees;
        self.pitch_degrees = 0.0;
        self.recoil = 0.0;
    }

    /// Detaches the player from the gun.
    pub fn detach(&mut self) {
        self.task_id = None;
        self.recoil = 0.0;
    }

    /// Reports whether the player is currently mounted.
    #[must_use]
    pub fn mounted(&self) -> bool {
        self.task_id.is_some()
    }

    /// Aims with deltas within the retail ±75 degree pitch limit.
    pub fn aim(&mut self, yaw_delta: f64, pitch_delta: f64) {
        if !self.mounted() {
            return;
        }

        self.yaw_degrees = (self.yaw_degrees + yaw_delta).rem_euclid(360.0);
        self.pitch_degrees = (self.pitch_degrees + pitch_delta).clamp(-75.0, 75.0);
    }

    /// Fires one round with recoil impulse when mounted and loaded.
    pub fn fire(&mut self) -> bool {
        if !self.mounted() || self.ammo <= 0 {
            return false;
        }

        self.ammo -= 1;
        self.recoil = (self.recoil + 0.1).min(1.0);
        self.pitch_degrees = (self.pitch_degrees + 0.1).min(75.0);

        true
    }

    /// Decays recoil one 30 Hz tick.
    pub fn step(&mut self) {
        self.advance(1.0 / 30.0);
    }

    /// Decays recoil by one real elapsed time delta in seconds.
    pub fn advance(&mut self, delta_seconds: f64) {
        if delta_seconds.is_finite() && delta_seconds > 0.0 {
            self.recoil = (self.recoil * 0.9_f64.powf(delta_seconds * 30.0)).max(0.0);
        }
    }
}
