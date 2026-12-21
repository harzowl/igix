//! Free-fly camera state, mouse look and speed adjustment.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::Vec3;
use igix_core::RenderPosition;
use igix_settings::Controls;

/// Pitch clamp that keeps the view direction away from the vertical pole.
const MAX_PITCH_RADIANS: f32 = FRAC_PI_2 - 0.01;

/// One frame of camera controls sampled from keys, mouse and wheel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct CameraInput {
    /// Forward axis from W and S in `-1..=1`.
    pub(crate) forward: f32,

    /// Right strafe axis from D and A in `-1..=1`.
    pub(crate) right: f32,

    /// World up axis from Space and Left Ctrl in `-1..=1`.
    pub(crate) up: f32,

    /// Whether Shift applies the boost multiplier.
    pub(crate) boost: bool,

    /// Relative mouse movement along screen X in pixels.
    pub(crate) look_x: f32,

    /// Relative mouse movement along screen Y in pixels.
    pub(crate) look_y: f32,

    /// Mouse wheel notches applied to the base speed.
    pub(crate) wheel_notches: f32,
}

/// Immutable camera control policy copied from settings.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CameraTuning {
    /// Multiplier applied while Shift is held.
    boost_multiplier: f32,

    /// World up and down speed in metres per second.
    vertical_speed: f32,

    /// Smallest base speed reachable with the mouse wheel.
    min_speed: f32,

    /// Largest base speed reachable with the mouse wheel.
    max_speed: f32,

    /// Multiplicative step factor per wheel notch.
    wheel_step_factor: f32,

    /// Mouse-look radians per relative pointer pixel.
    mouse_sensitivity: f32,
}

impl CameraTuning {
    /// Captures immutable camera policy from generated viewer controls.
    pub(crate) fn from_controls(controls: &Controls) -> Self {
        Self {
            boost_multiplier: controls.boost_multiplier,
            vertical_speed: controls.vertical_speed,
            min_speed: controls.min_speed,
            max_speed: controls.max_speed,
            wheel_step_factor: controls.wheel_step_factor,
            mouse_sensitivity: controls.mouse_sensitivity,
        }
    }
}

/// Mutable camera pose, speed and boost state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CameraState {
    /// Render-local position in engine metres.
    position: RenderPosition,

    /// Yaw in radians around world up.
    yaw: f32,

    /// Pitch in radians above the horizon.
    pitch: f32,

    /// Current base movement speed adjusted by the mouse wheel.
    base_speed: f32,

    /// Whether the last active frame held the boost key.
    boosting: bool,
}

impl CameraState {
    /// Builds one camera state at the extracted spawn pose.
    pub(crate) fn new(position: RenderPosition, yaw: f32, pitch: f32, base_speed: f32) -> Self {
        Self {
            position,
            yaw: normalize_yaw(yaw),
            pitch: pitch.clamp(-MAX_PITCH_RADIANS, MAX_PITCH_RADIANS),
            base_speed,
            boosting: false,
        }
    }

    /// Applies mouse look with rightward motion turning right and down looking down.
    fn apply_look(&mut self, delta_x: f32, delta_y: f32, tuning: &CameraTuning) {
        if !delta_x.is_finite() || !delta_y.is_finite() {
            return;
        }

        self.yaw = normalize_yaw(self.yaw - delta_x * tuning.mouse_sensitivity);
        self.pitch = (self.pitch - delta_y * tuning.mouse_sensitivity)
            .clamp(-MAX_PITCH_RADIANS, MAX_PITCH_RADIANS);
    }

    /// Adjusts the base movement speed by wheel notches within configured bounds.
    fn adjust_speed(&mut self, notches: f32, tuning: &CameraTuning) {
        if !notches.is_finite() || notches == 0.0 {
            return;
        }

        let scaled = self.base_speed * tuning.wheel_step_factor.powf(notches);

        self.base_speed = scaled.clamp(tuning.min_speed, tuning.max_speed);
    }

    /// Applies translation and boost state for one real frame delta.
    fn translate(&mut self, input: CameraInput, delta_seconds: f32, tuning: &CameraTuning) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            self.boosting = false;

            return;
        }

        let forward = self.view_forward();
        let right = self.view_right();
        let planar = combined_planar(forward, right, input.forward, input.right);
        let speed = self.speed_with_boost(input.boost, tuning);
        let vertical = sanitize_axis(input.up) * tuning.vertical_speed;
        let move_offset = planar * speed * delta_seconds + Vec3::Y * vertical * delta_seconds;

        self.position = offset_position(self.position, move_offset);
        self.boosting = input.boost;
    }

    /// Copies another camera pose into this state.
    fn set_pose(&mut self, position: RenderPosition, yaw: f32, pitch: f32) {
        self.position = position;
        self.yaw = normalize_yaw(yaw);
        self.pitch = pitch.clamp(-MAX_PITCH_RADIANS, MAX_PITCH_RADIANS);
    }

    /// Returns the effective movement speed including active boost.
    fn current_speed(&self, tuning: &CameraTuning) -> f32 {
        self.speed_with_boost(self.boosting, tuning)
    }

    /// Returns the movement speed for one requested boost state.
    fn speed_with_boost(&self, boosting: bool, tuning: &CameraTuning) -> f32 {
        if boosting {
            self.base_speed * tuning.boost_multiplier
        } else {
            self.base_speed
        }
    }

    /// Computes the unit view direction matching the renderer camera basis.
    fn view_forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();

        Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch)
    }

    /// Computes the horizontal right vector matching the renderer camera basis.
    fn view_right(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();

        horizontal_vec3(-cos_yaw, sin_yaw)
    }
}

/// Editable viewer camera composing immutable tuning with mutable state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FreeFlyCamera {
    /// Immutable control policy from settings.
    tuning: CameraTuning,

    /// Mutable pose, speed and boost state.
    state: CameraState,
}

impl FreeFlyCamera {
    /// Builds a camera at the extracted spawn pose with configured controls.
    pub(crate) fn new(position: RenderPosition, yaw: f32, pitch: f32, controls: &Controls) -> Self {
        Self {
            tuning: CameraTuning::from_controls(controls),
            state: CameraState::new(position, yaw, pitch, controls.move_speed),
        }
    }

    /// Applies mouse look with rightward motion turning right and down looking down.
    pub(crate) fn apply_look(&mut self, delta_x: f32, delta_y: f32) {
        self.state.apply_look(delta_x, delta_y, &self.tuning);
    }

    /// Adjusts the base movement speed by wheel notches within configured bounds.
    pub(crate) fn adjust_speed(&mut self, notches: f32) {
        self.state.adjust_speed(notches, &self.tuning);
    }

    /// Advances look, speed and translation for one real frame delta.
    pub(crate) fn advance(&mut self, input: CameraInput, delta_seconds: f32) {
        self.apply_look(input.look_x, input.look_y);
        self.adjust_speed(input.wheel_notches);
        self.state.translate(input, delta_seconds, &self.tuning);
    }

    /// Copies another camera pose into this free-fly camera.
    pub(crate) fn set_pose(&mut self, position: RenderPosition, yaw: f32, pitch: f32) {
        self.state.set_pose(position, yaw, pitch);
    }

    /// Returns the current render-local position in metres.
    pub(crate) fn position(&self) -> RenderPosition {
        self.state.position
    }

    /// Returns the current yaw in radians.
    pub(crate) fn yaw(&self) -> f32 {
        self.state.yaw
    }

    /// Returns the current pitch in radians.
    pub(crate) fn pitch(&self) -> f32 {
        self.state.pitch
    }

    /// Returns the base movement speed in metres per second.
    #[cfg(test)]
    pub(crate) fn base_speed(&self) -> f32 {
        self.state.base_speed
    }

    /// Returns the effective movement speed including active boost.
    pub(crate) fn current_speed(&self) -> f32 {
        self.state.current_speed(&self.tuning)
    }
}

/// Creates a horizontal vector with zero vertical component.
fn horizontal_vec3(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// Combines forward and right axes and limits diagonal speed to unit length.
fn combined_planar(forward: Vec3, right: Vec3, forward_axis: f32, right_axis: f32) -> Vec3 {
    let mut planar = forward * sanitize_axis(forward_axis) + right * sanitize_axis(right_axis);

    if planar.length_squared() > 1.0 {
        planar = planar.normalize();
    }

    planar
}

/// Replaces non-finite axis input with zero and clamps finite input to unit range.
fn sanitize_axis(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Adds a render-local offset and converts back to the shared position type.
fn offset_position(position: RenderPosition, offset: Vec3) -> RenderPosition {
    let base = Vec3::new(position.x, position.y, position.z) + offset;

    RenderPosition {
        x: base.x,
        y: base.y,
        z: base.z,
    }
}

/// Wraps an angle into the `-pi..=pi` interval for stable HUD display.
fn normalize_yaw(angle: f32) -> f32 {
    let wrapped = angle.rem_euclid(TAU);

    if wrapped > PI { wrapped - TAU } else { wrapped }
}
