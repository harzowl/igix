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
}

impl Default for PlayerControllerAimState {
    fn default() -> Self {
        Self::builder().build()
    }
}
