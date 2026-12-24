//! Electric-fence shock hazard advancement against loaded fence task volumes.

use crate::error::GameplayError;
use crate::player::WorldVector;

use super::GameplaySession;

/// Vertical offset in metres from player feet to the sampled torso point.
const PLAYER_BODY_SAMPLE_HEIGHT_METRES: f64 = 1.0;

/// Authored fence-shock sound queued when the player survives a shock.
const FENCE_SHOCK_SOUND: &str = "elfence_spark1";

impl GameplaySession {
    /// Evaluates active electric-fence volumes against the player body.
    ///
    /// The recovered `Fence` shock callback applies `fall_sound_limit` damage
    /// and a 45-tick player lockout when the body enters an active fence's
    /// front plane box. Returns `true` when a shock fired this tick.
    pub(super) fn advance_fence_hazards(&mut self) -> Result<bool, GameplayError> {
        self.validate_fence_hazards()?;

        let scale = self
            .session_definitions
            .definitions
            .player
            .general
            .fence_shock_damage_scale();
        let body_point = self
            .session_player
            .player
            .position()
            .offset_by(WorldVector::vertical(PLAYER_BODY_SAMPLE_HEIGHT_METRES));
        let in_active_fence = self.state.dynamic_state.fence_hazards.iter().any(|hazard| {
            !self.fence_destroyed(hazard.raw_task_index)
                && self
                    .session_flow
                    .flow
                    .fence_active(hazard.raw_task_index)
                    .unwrap_or(false)
                && hazard.contains_point(body_point)
        });

        if !in_active_fence || !self.session_player.player.apply_fence_shock(scale) {
            return Ok(false);
        }

        if self.session_player.player.health() > 0.0 {
            self.queue_effect_sound(FENCE_SHOCK_SOUND, body_point, false);
        }

        Ok(true)
    }

    /// Validates fence shock state has matching flow tasks and active geometry.
    pub(super) fn validate_fence_hazards(&self) -> Result<(), GameplayError> {
        for hazard in &self.state.dynamic_state.fence_hazards {
            if self
                .session_flow
                .flow
                .fence_active(hazard.raw_task_index)
                .is_none()
            {
                return Err(GameplayError::without_offset(
                    crate::GameplayErrorKind::UnknownDefinition,
                    &self.state.dynamic_state.mission_context.rel,
                    format!(
                        "fence hazard raw task {} has no loaded Fence task",
                        hazard.raw_task_index
                    ),
                ));
            }
        }

        for fence in self.session_flow.flow.fence_states() {
            if fence.active
                && !self
                    .state
                    .dynamic_state
                    .fence_hazards
                    .iter()
                    .any(|hazard| hazard.raw_task_index == fence.raw_task_index)
            {
                return Err(GameplayError::without_offset(
                    crate::GameplayErrorKind::InvalidValue,
                    &self.state.dynamic_state.mission_context.rel,
                    format!(
                        "active fence raw task {} has no shock geometry",
                        fence.raw_task_index
                    ),
                ));
            }
        }

        Ok(())
    }
}
