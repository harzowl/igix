//! Security camera sweep, view-cone detection and pose state.

use igix_core::EnginePosition;

use crate::coords::ObjectPositionExt;
use crate::error::GameplayError;
use crate::flow::objects::init::{field_float, field_position};
use crate::flow::types::ScameraPose;
use crate::player::WorldVector;

/// Raw pitch toward which inactive camera lenses settle.
const IDLE_PITCH: f32 = -1.308_996_9;

/// Per-tick lens pitch slew in radians.
const PITCH_STEP: f32 = 0.043_633_233;

/// Per-tick target-tracking turn limit in radians.
const TURN_LIMIT: f32 = 0.013_089_97;

/// Target yaw error below which tracking does not turn.
const TURN_THRESHOLD: f32 = 0.087_266_47;

/// Ticks before a newly acquired target reports detection.
const DETECTION_DELAY_TICKS: i32 = 90;

/// Ticks to wait after losing a target before resuming sweep.
const MOVE_DELAY_TICKS: i32 = 60;

/// Maximum simulation ticks executed for one frame delta.
const MAX_FRAME_TICKS: i32 = 8;

/// Mutable security-camera sweep and detection state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraState {
    /// Render-local holder pivot.
    pivot: WorldVector,

    /// Raw holder yaw angle.
    holder_gamma: f32,

    /// Additional raw camera yaw offset.
    camera_gamma: f32,

    /// Raw camera pitch angle.
    camera_alpha: f32,

    /// Positive local sweep limit in degrees.
    right_degrees: f32,

    /// Negative local sweep limit in degrees.
    left_degrees: f32,

    /// Sweep rate in degrees per second.
    speed_degrees_per_second: f32,

    /// Pause at sweep endpoints in seconds.
    gamma_delay_seconds: f32,

    /// Vertical view-cone field of view in degrees.
    viewcone_alpha_degrees: f32,

    /// Horizontal view-cone field of view in degrees.
    viewcone_gamma_degrees: f32,

    /// View-cone range in metres.
    viewcone_length: f32,

    /// Current lens pitch in radians.
    lens_pitch: f32,

    /// Current lens local yaw in radians.
    lens_yaw: f32,

    /// Current idle sweep target in radians.
    sweep_target: f32,

    /// Remaining wait ticks before sweep resumes.
    sweep_wait_ticks: i32,

    /// Sweep direction marker using engine states `0`, `1` and `-1`.
    sweep_direction: i32,

    /// Remaining target detection delay ticks.
    detection_timer: i32,

    /// Whether the observer currently lies in the view cone and line of sight.
    target_visible: bool,

    /// Whether the camera is powered and not destroyed.
    active: bool,

    /// Whether a shooter-supplied line-of-sight test is clear.
    line_of_sight: bool,

    /// Accumulated fractional 30 Hz ticks.
    pending_ticks: f64,
}

/// Output of advancing one security camera by a real delta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct ScameraStep {
    /// Whether detection is active after this frame.
    pub(in crate::flow) detection: bool,

    /// Remaining detection delay ticks.
    pub(in crate::flow) detection_timer: i32,
}

/// Lower and upper lens yaw sweep limits in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SweepBounds {
    /// Most negative lens yaw allowed by the right sweep degree limit.
    lower: f32,

    /// Most positive lens yaw allowed by the left sweep degree limit.
    upper: f32,
}

impl ScameraState {
    /// Builds camera behavior from one projected SCamera record.
    pub(in crate::flow) fn from_record(
        record: &crate::mission::GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let holder_position = field_position(record, "Holder Position")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Holder Position"))?;
        let pivot = holder_position.object_to_local(origin_engine);
        let holder_gamma = field_float(record, "Holder Gamma")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Holder Gamma"))?;
        let camera_gamma = field_float(record, "Camera Gamma")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Camera Gamma"))?;
        let camera_alpha = field_float(record, "Camera Alpha")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Camera Alpha"))?;
        let right_degrees = field_float(record, "Rotate Gamma Right (d)").ok_or_else(|| {
            GameplayError::missing_field(record, "SCamera", "Rotate Gamma Right (d)")
        })?;
        let left_degrees = field_float(record, "Rotate Gamma Left (d)").ok_or_else(|| {
            GameplayError::missing_field(record, "SCamera", "Rotate Gamma Left (d)")
        })?;
        let speed_degrees_per_second =
            field_float(record, "Rotate Gamma Speed (d/s)").ok_or_else(|| {
                GameplayError::missing_field(record, "SCamera", "Rotate Gamma Speed (d/s)")
            })?;
        let gamma_delay_seconds = field_float(record, "Gamma Delay (s)")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Gamma Delay (s)"))?;
        let viewcone_alpha_degrees = field_float(record, "Viewcone Alpha (d)")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Viewcone Alpha (d)"))?;
        let viewcone_gamma_degrees = field_float(record, "Viewcone Gamma (d)")
            .ok_or_else(|| GameplayError::missing_field(record, "SCamera", "Viewcone Gamma (d)"))?;
        let viewcone_length = field_float(record, "Viewcone length (m)").ok_or_else(|| {
            GameplayError::missing_field(record, "SCamera", "Viewcone length (m)")
        })?;

        Ok(Self {
            pivot,
            holder_gamma,
            camera_gamma,
            camera_alpha,
            right_degrees,
            left_degrees,
            speed_degrees_per_second,
            gamma_delay_seconds,
            viewcone_alpha_degrees,
            viewcone_gamma_degrees,
            viewcone_length,
            lens_pitch: 0.0,
            lens_yaw: 0.0,
            sweep_target: 0.0,
            sweep_wait_ticks: 0,
            sweep_direction: 0,
            detection_timer: 0,
            target_visible: false,
            active: false,
            line_of_sight: true,
            pending_ticks: 0.0,
        })
    }

    /// Sets the shooter-supplied line-of-sight result for this camera.
    pub(in crate::flow) fn set_line_of_sight(&mut self, clear: bool) {
        self.line_of_sight = clear;
    }

    /// Advances lens motion and detection by a real frame delta.
    pub(in crate::flow) fn step(
        &mut self,
        delta_seconds: f64,
        active: bool,
        exploded: bool,
        observer: Option<WorldVector>,
    ) -> ScameraStep {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        self.active = active && !exploded;
        self.pending_ticks = (self.pending_ticks + delta * 30.0).min(f64::from(MAX_FRAME_TICKS));

        let ticks = self.pending_ticks.floor() as i32;

        self.pending_ticks -= f64::from(ticks);

        for _ in 0..ticks {
            self.step_tick(observer);
        }

        ScameraStep {
            detection: self.detection(),
            detection_timer: self.detection_timer,
        }
    }

    /// Executes one 30 Hz camera logic tick.
    fn step_tick(&mut self, observer: Option<WorldVector>) {
        if !self.active {
            self.lens_pitch = approach(self.lens_pitch, IDLE_PITCH, PITCH_STEP);
            self.target_visible = false;
            self.detection_timer = 0;

            return;
        }

        self.lens_pitch = approach(self.lens_pitch, self.camera_alpha, PITCH_STEP);

        let visible = observer.is_some_and(|point| self.inside_view_cone(point));

        if visible {
            self.track_target(observer);
        } else {
            self.patrol_sweep();
        }
    }

    /// Tracks one visible observer with detection delay and yaw clamping.
    fn track_target(&mut self, observer: Option<WorldVector>) {
        if !self.target_visible {
            self.target_visible = true;
            self.detection_timer = DETECTION_DELAY_TICKS;
        }

        if self.detection_timer > 0 {
            self.detection_timer -= 1;
        }

        if let Some(observer) = observer {
            self.turn_toward(observer);
        }
    }

    /// Turns the lens toward the visible observer within its authored limits.
    fn turn_toward(&mut self, observer: WorldVector) {
        let offset = observer.minus(self.pivot);
        let horizontal = offset.horizontal_length();

        if horizontal <= 1.0e-6 {
            return;
        }

        let target_yaw = (-offset.z).atan2(offset.x) as f32;
        let base_yaw = self.holder_gamma + self.camera_gamma;
        let error = wrap_angle(target_yaw - base_yaw - self.lens_yaw);

        if error.abs() <= TURN_THRESHOLD {
            return;
        }

        let turn = error.clamp(-TURN_LIMIT, TURN_LIMIT);
        let bounds = self.sweep_bounds();

        self.lens_yaw = (self.lens_yaw + turn).clamp(bounds.lower, bounds.upper);
    }

    /// Resumes the idle patrol sweep after the recovered move delay.
    fn patrol_sweep(&mut self) {
        if self.target_visible {
            self.target_visible = false;
            self.sweep_wait_ticks = MOVE_DELAY_TICKS;
        }

        self.detection_timer = 0;

        if self.sweep_wait_ticks > 0 {
            self.sweep_wait_ticks -= 1;

            return;
        }

        let bounds = self.sweep_bounds();

        if self.sweep_direction == 0 {
            self.sweep_direction = 1;
            self.sweep_target = bounds.upper;
        }

        let speed = self.speed_degrees_per_second.max(0.0).to_radians() / 30.0;

        if speed > 0.0 {
            self.lens_yaw = approach(self.lens_yaw, self.sweep_target, speed);
        }

        if (self.lens_yaw - self.sweep_target).abs() <= 1.0e-5 {
            self.sweep_wait_ticks = (self.gamma_delay_seconds * 30.0).round() as i32;

            if self.sweep_direction == -1 {
                self.sweep_direction = 1;
                self.sweep_target = bounds.upper;
            } else {
                self.sweep_direction = -1;
                self.sweep_target = bounds.lower;
            }
        }
    }

    /// Returns whether the observer lies in the view cone and line of sight.
    fn inside_view_cone(&self, observer: WorldVector) -> bool {
        if !self.line_of_sight || self.viewcone_length <= 0.0 {
            return false;
        }

        let offset = observer.minus(self.pivot);
        let distance = offset.length();

        if distance <= 1.0e-6 || distance > f64::from(self.viewcone_length) {
            return false;
        }

        let horizontal = offset.horizontal_length();

        if horizontal <= 1.0e-6 {
            return false;
        }

        let yaw = self.holder_gamma + self.camera_gamma + self.lens_yaw;
        let forward_x = f64::from(yaw.cos());
        let forward_z = f64::from(-yaw.sin());
        let unit_x = offset.x / horizontal;
        let unit_z = offset.z / horizontal;
        let horizontal_alignment =
            (forward_x * unit_x + forward_z * unit_z).clamp(-1.0, 1.0) as f32;
        let horizontal_angle = horizontal_alignment.acos();
        let half_gamma = self.viewcone_gamma_degrees.max(0.0).to_radians() * 0.5;

        if horizontal_angle > half_gamma + 1.0e-4 {
            return false;
        }

        let vertical_angle = (offset.y / distance).clamp(-1.0, 1.0).asin() as f32;
        let half_alpha = self.viewcone_alpha_degrees.max(0.0).to_radians() * 0.5;

        (vertical_angle - self.lens_pitch).abs() <= half_alpha + 1.0e-4
    }

    /// Returns the authored local sweep bounds in radians.
    fn sweep_bounds(&self) -> SweepBounds {
        SweepBounds {
            lower: -self.right_degrees.max(0.0).to_radians(),
            upper: self.left_degrees.max(0.0).to_radians(),
        }
    }

    /// Reports whether the camera currently reports detection.
    pub(in crate::flow) fn detection(&self) -> bool {
        self.active && self.target_visible && self.detection_timer == 0
    }

    /// Builds one public pose snapshot for this camera.
    pub(in crate::flow) fn pose(&self, task_id: i32) -> ScameraPose {
        ScameraPose {
            task_id,
            position: self.pivot,
            yaw_radians: self.holder_gamma + self.camera_gamma + self.lens_yaw,
            pitch_radians: self.lens_pitch,
            half_horizontal_radians: self.viewcone_gamma_degrees.max(0.0).to_radians() * 0.5,
            half_vertical_radians: self.viewcone_alpha_degrees.max(0.0).to_radians() * 0.5,
            range_metres: self.viewcone_length,
            active: self.active,
            detection: self.detection(),
        }
    }
}

/// Moves one value toward target by at most one step.
fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {
        (value + step).min(target)
    } else if value > target {
        (value - step).max(target)
    } else {
        value
    }
}

/// Wraps an angle error into `-pi..=pi`.
fn wrap_angle(angle: f32) -> f32 {
    let mut wrapped = angle % std::f32::consts::TAU;

    if wrapped > std::f32::consts::PI {
        wrapped -= std::f32::consts::TAU;
    } else if wrapped < -std::f32::consts::PI {
        wrapped += std::f32::consts::TAU;
    }

    wrapped
}
