//! Aim, interaction and mounted-gun controller state.

use super::super::collision::CollisionWorld;
use super::super::types::{CameraLeanOffset, InteractionTarget, PlayerFrame, StationaryGunView};
use super::{TICK_SECONDS, approach_aim_offset};

/// One active landing camera/view-model dip state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::player) struct PlayerFallLandingState {
    /// Armed landing dip amplitude in metres, negative for a downward view drop.
    pub(in crate::player) amplitude_metres: f64,

    /// Landing dip phase in radians, sampled before advancing each tick.
    pub(in crate::player) phase_radians: f64,

    /// Current landing dip camera offset in metres, non-positive while active.
    pub(in crate::player) offset_metres: f64,
}

/// Stationary-gun view, target and aim progress state for the player controller.
#[derive(Debug, bon::Builder)]
pub struct PlayerControllerAimState {
    /// Optional mounted stationary-gun view state.
    #[builder(skip = None)]
    pub(in crate::player) gun_view: Option<StationaryGunView>,

    /// Active interaction target being held.
    #[builder(skip = None)]
    pub(in crate::player) active_target: Option<InteractionTarget>,

    /// Accumulated interaction hold seconds.
    #[builder(skip = 0.0)]
    pub(in crate::player) progress_seconds: f64,

    /// Cached frame for paused state returns.
    #[builder(skip = None)]
    pub(in crate::player) paused_frame: Option<PlayerFrame>,

    /// Accumulated upward weapon recoil offset in degrees.
    #[builder(skip = 0.0)]
    pub(in crate::player) recoil_pitch_degrees: f64,

    /// Accumulated lateral weapon recoil offset in degrees.
    #[builder(skip = 0.0)]
    pub(in crate::player) recoil_yaw_degrees: f64,

    /// Recovered Peek lean offsets in metres applied to the camera eye.
    #[builder(skip = CameraLeanOffset::default())]
    pub(in crate::player) lean_offset: CameraLeanOffset,

    /// Field-of-view multiplier from the loaded weapon optic state.
    #[builder(skip = 1.0)]
    pub(in crate::player) fov_scale: f64,

    /// Whether the loaded binocular view is active.
    #[builder(skip = false)]
    pub(in crate::player) binocular_active: bool,

    /// Current binocular horizontal half-FOV tangent.
    #[builder(skip = 1.0)]
    pub(in crate::player) binocular_fov_tangent: f64,

    /// Recovered landing camera and view-model dip state.
    #[builder(skip = PlayerFallLandingState::default())]
    pub(in crate::player) fall_landing: PlayerFallLandingState,

    /// Current wall-proximity view-model shift along the look axis in metres.
    #[builder(skip = 0.0)]
    pub(in crate::player) view_model_forward_offset_metres: f64,
}

impl Default for PlayerControllerAimState {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl super::PlayerController {
    /// Returns the current loaded weapon field-of-view multiplier.
    #[must_use]
    pub fn weapon_fov_scale(&self) -> f64 {
        self.aim_state.fov_scale
    }

    /// Sets the loaded weapon field-of-view multiplier.
    pub fn set_weapon_fov_scale(&mut self, scale: f64) {
        self.aim_state.fov_scale = scale;
    }

    /// Reports whether the loaded binocular view is active.
    #[must_use]
    pub fn binocular_active(&self) -> bool {
        self.aim_state.binocular_active
    }

    /// Returns the current binocular horizontal half-FOV tangent.
    #[must_use]
    pub fn binocular_fov_tangent(&self) -> f64 {
        self.aim_state.binocular_fov_tangent
    }

    /// Updates binocular active state and its current FOV tangent.
    pub fn set_binocular_state(&mut self, active: bool, tangent: f64) {
        self.aim_state.binocular_active = active;
        self.aim_state.binocular_fov_tangent = tangent;
    }

    /// Returns the current landing camera dip offset in world metres.
    #[must_use]
    pub(crate) fn fall_camera_offset_metres(&self) -> f64 {
        self.aim_state.fall_landing.offset_metres
    }

    /// Returns the extra vertical offset applied to the first-person view model.
    ///
    /// Recovered `UpdateHumanTaskAimAndCollision` adds `0.075` times the
    /// landing dip to the view-model rig position on top of the dipped eye.
    #[must_use]
    pub(crate) fn fall_view_model_offset_metres(&self) -> f64 {
        self.aim_state.fall_landing.offset_metres * FALL_VIEW_MODEL_DIP_SHARE
    }

    /// Returns the current recovered wall-proximity view-model shift in metres.
    ///
    /// The value is signed along the camera look axis: negative values pull the
    /// rig toward the eye when a wall lies inside the recovered forward probe.
    #[must_use]
    pub(crate) fn view_model_forward_offset_metres(&self) -> f64 {
        self.aim_state.view_model_forward_offset_metres
    }

    /// Advances the recovered first-person view-model wall-avoidance shift.
    ///
    /// `UpdateHumanTaskAimAndCollision` traces `2048` raw units (`0.5 m`) from
    /// the eye along the view axis each 30 Hz tick. A hit sets the target to
    /// the hit distance minus the probe length and retracts at `1/36 m` per
    /// tick; no hit returns to zero at `1/54 m` per tick. Step distance scales
    /// with elapsed time so the motion keeps fixed-tick timing at any frame rate.
    pub(super) fn update_view_model_wall_offset(
        &mut self,
        world: &CollisionWorld,
        delta_seconds: f64,
    ) {
        let eye = self.eye_position(world);
        let direction = self.look_direction();
        let end = eye.offset_by(direction.scale(VIEW_MODEL_WALL_PROBE_METRES));
        let target = world
            .segment_hit(eye, end)
            .map_or(0.0, |hit| hit.distance - VIEW_MODEL_WALL_PROBE_METRES);
        let step = if target == 0.0 {
            VIEW_MODEL_WALL_RETURN_STEP_METRES
        } else {
            VIEW_MODEL_WALL_RETRACT_STEP_METRES
        };
        let ticks = (delta_seconds / TICK_SECONDS).max(0.0);
        let current = self.aim_state.view_model_forward_offset_metres;

        self.aim_state.view_model_forward_offset_metres =
            approach_aim_offset(current, step * ticks, target);
    }
}

/// Share of the landing camera dip applied again to the view-model rig.
pub(super) const FALL_VIEW_MODEL_DIP_SHARE: f64 = 0.075;

/// Recovered view-model wall-probe length along the look axis in metres.
///
/// `UpdateHumanTaskAimAndCollision` casts `2048` raw units forward from the
/// eye position before applying the wall-proximity retraction shift.
const VIEW_MODEL_WALL_PROBE_METRES: f64 = 2048.0 / 4096.0;

/// Recovered view-model retraction step per 30 Hz tick while a wall is inside the probe.
///
/// `UpdateHumanTaskAimAndCollision` steps `113.77777862548828` raw units toward
/// the hit distance minus the probe length.
const VIEW_MODEL_WALL_RETRACT_STEP_METRES: f64 = 113.777_778_625_488_28 / 4096.0;

/// Recovered view-model return step per 30 Hz tick when the probe hits no wall.
///
/// `UpdateHumanTaskAimAndCollision` steps `75.85185241699219` raw units back
/// toward zero.
const VIEW_MODEL_WALL_RETURN_STEP_METRES: f64 = 75.851_852_416_992_19 / 4096.0;
