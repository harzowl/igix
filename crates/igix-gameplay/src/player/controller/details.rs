//! Aim, interaction and mounted-gun controller state.

use super::super::types::{InteractionTarget, PlayerFrame, StationaryGunView};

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

    /// Recovered player action-state lateral view-model aim offset in metres.
    #[builder(skip = 0.0)]
    pub(in crate::player) view_model_lateral_offset_metres: f64,

    /// Recovered player action-state vertical view-model aim offset in metres.
    #[builder(skip = 0.0)]
    pub(in crate::player) view_model_vertical_offset_metres: f64,

    /// Field-of-view multiplier from the loaded weapon optic state.
    #[builder(skip = 1.0)]
    pub(in crate::player) fov_scale: f64,

    /// Whether the loaded binocular view is active.
    #[builder(skip = false)]
    pub(in crate::player) binocular_active: bool,

    /// Current binocular horizontal half-FOV tangent.
    #[builder(skip = 1.0)]
    pub(in crate::player) binocular_fov_tangent: f64,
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
}
