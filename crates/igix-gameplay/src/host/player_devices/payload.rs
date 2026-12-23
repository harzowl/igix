//! Authored missile smoke and sound effect payload resolution.

use crate::definitions::MissilePhysicsPayload;
use crate::definitions::MissileSmokeMode;
use crate::definitions::WeaponDefinition;
use crate::error::GameplayError;
use crate::systems::{EffectSprite, MissileTrailConfig};

use super::missile_error;

/// Authored smoke trail and sound payload resolved for one direct missile.
pub(super) struct MissileEffectPayload {
    /// Loaded trail configuration when the authored smoke mode emits smoke.
    pub(super) trail: Option<MissileTrailConfig>,

    /// Sound definition name carried by the physics effect payload.
    pub(super) sound_name: String,
}

/// Resolves the authored smoke trail and sound payload for a direct missile.
impl MissileEffectPayload {
    /// Resolves the authored smoke trail and sound payload for a direct missile.
    pub(super) fn resolve(
        payload: &MissilePhysicsPayload,
        weapon: &WeaponDefinition,
    ) -> Result<Self, GameplayError> {
        let trail = match payload.smoke_mode {
            MissileSmokeMode::None => None,
            MissileSmokeMode::Normal => Some(resolve_trail(payload, weapon)?),
        };

        Ok(Self {
            trail,
            sound_name: payload.sound_name.clone(),
        })
    }
}

/// Builds one loaded missile trail configuration from validated payload fields.
fn resolve_trail(
    payload: &MissilePhysicsPayload,
    weapon: &WeaponDefinition,
) -> Result<MissileTrailConfig, GameplayError> {
    let sprite = EffectSprite::from_file_name(&payload.smoke_sprite).ok_or_else(|| {
        missile_error(
            crate::GameplayErrorKind::InvalidValue,
            weapon,
            format!(
                "unsupported direct missile smoke sprite '{}'",
                payload.smoke_sprite
            ),
        )
    })?;
    let emit_interval_ticks = (payload.emit_threshold + 0.5).floor();

    if !emit_interval_ticks.is_finite() || emit_interval_ticks > f32::from(u16::MAX) {
        return Err(missile_error(
            crate::GameplayErrorKind::InvalidValue,
            weapon,
            "direct missile smoke emission threshold is out of range".to_owned(),
        ));
    }

    Ok(MissileTrailConfig {
        sprite,
        emission_ticks: payload.emission_ticks,
        emit_interval_ticks: (emit_interval_ticks.max(1.0) as u32),
        sample_spacing_metres: payload.smoke_size_metres,
        base_size_metres: payload.smoke_size_metres,
        max_size_metres: payload.max_smoke_size_metres,
        duration_seconds: payload.trail_duration_seconds,
    })
}
