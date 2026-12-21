//! Security-camera authored and mutable state records.

use crate::player::WorldVector;

/// Security camera yaw offsets.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraCamera {
    /// Additional raw camera yaw offset.
    pub(super) camera_gamma: f32,

    /// Raw camera pitch angle.
    pub(super) camera_alpha: f32,
}

/// Security camera view-cone angles and length.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraViewcone {
    /// Vertical view-cone field of view in degrees.
    pub(super) viewcone_alpha_degrees: f32,

    /// Horizontal view-cone field of view in degrees.
    pub(super) viewcone_gamma_degrees: f32,

    /// View-cone range in metres.
    pub(super) viewcone_length: f32,
}

/// Security camera lens pitch and yaw.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraLens {
    /// Current lens pitch in radians.
    pub(super) lens_pitch: f32,

    /// Current lens local yaw in radians.
    pub(super) lens_yaw: f32,
}

/// Security camera idle sweep target, wait ticks and direction.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraSweep {
    /// Current idle sweep target in radians.
    pub(super) sweep_target: f32,

    /// Remaining wait ticks before sweep resumes.
    pub(super) sweep_wait_ticks: i32,

    /// Sweep direction marker using engine states `0`, `1` and `-1`.
    pub(super) sweep_direction: i32,
}

/// Security camera holder, patrol speed, visibility and activation state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraCore {
    /// Raw holder yaw angle.
    pub(super) holder_gamma: f32,

    /// Positive local sweep limit in degrees.
    pub(super) right_degrees: f32,

    /// Negative local sweep limit in degrees.
    pub(super) left_degrees: f32,

    /// Sweep rate in degrees per second.
    pub(super) speed_degrees_per_second: f32,

    /// Pause at sweep endpoints in seconds.
    pub(super) gamma_delay_seconds: f32,

    /// Remaining target detection delay ticks.
    pub(super) detection_timer: i32,

    /// Whether the observer currently lies in the view cone and line of sight.
    pub(super) target_visible: bool,

    /// Whether the camera is powered and not destroyed.
    pub(super) active: bool,

    /// Whether a shooter-supplied line-of-sight test is clear.
    pub(super) line_of_sight: bool,

    /// Accumulated fractional 30 Hz ticks.
    pub(super) pending_ticks: f64,
}

/// Mutable security-camera sweep and detection state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ScameraState {
    /// Render-local holder pivot.
    pub(super) pivot: WorldVector,

    /// Security camera holder, patrol speed, visibility and activation state.
    pub(super) scamera_core: ScameraCore,

    /// Security camera yaw offsets.
    pub(super) scamera_camera: ScameraCamera,

    /// Security camera view-cone angles and length.
    pub(super) scamera_viewcone: ScameraViewcone,

    /// Security camera lens pitch and yaw.
    pub(super) scamera_lens: ScameraLens,

    /// Security camera idle sweep target, wait ticks and direction.
    pub(super) scamera_sweep: ScameraSweep,
}

/// Output of advancing one security camera by a real delta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::flow) struct ScameraStep {
    /// Whether detection is active after this frame.
    pub(in crate::flow) detection: bool,

    /// Remaining detection delay ticks.
    pub(in crate::flow) detection_timer: i32,
}
