//! Authored missile smoke and sound effect payload resolution.

use crate::definitions::PhysicsEffectPayload;
use crate::definitions::WeaponDefinition;
use crate::definitions::physics::MissileSmokeMode;
use crate::error::GameplayError;
use crate::systems::EffectSprite;

use super::missile_error;

/// Authored smoke sprite and sound payload resolved for one direct missile.
pub(super) struct MissileEffectPayload {
    /// Optional trail sprite selected by the authored smoke mode.
    pub(super) smoke_sprite: Option<EffectSprite>,

    /// Sound definition name carried by the physics effect payload.
    pub(super) sound_name: String,
}

/// Resolves the authored smoke sprite and sound payload for a direct missile.
impl MissileEffectPayload {
    /// Resolves the authored smoke sprite and sound payload for a direct missile.
    pub(super) fn resolve(
        effect_payload: &PhysicsEffectPayload,
        weapon: &WeaponDefinition,
    ) -> Result<Self, GameplayError> {
        let smoke_mode = effect_payload.missile_smoke_mode().ok_or_else(|| {
            let reason = match effect_payload.smoke_mode.as_deref() {
                Some(mode) => format!("unsupported missile smoke mode '{mode}'"),
                None => {
                    "direct missile physics definition is missing an authored smoke mode".to_owned()
                }
            };

            missile_error(crate::GameplayErrorKind::InvalidValue, weapon, reason)
        })?;
        let smoke_sprite = match smoke_mode {
            MissileSmokeMode::None => None,
            MissileSmokeMode::Normal => Some(
                effect_payload
                    .smoke_sprite
                    .as_deref()
                    .and_then(EffectSprite::from_file_name)
                    .ok_or_else(|| {
                        missile_error(
                            crate::GameplayErrorKind::InvalidValue,
                            weapon,
                            "direct missile physics definition is missing an authored smoke sprite payload"
                                .to_owned(),
                        )
                    })?,
            ),
        };
        let sound_name = effect_payload.sound_name.clone().ok_or_else(|| {
            missile_error(
                crate::GameplayErrorKind::InvalidValue,
                weapon,
                "direct missile physics definition is missing an authored effect sound payload"
                    .to_owned(),
            )
        })?;

        Ok(Self {
            smoke_sprite,
            sound_name,
        })
    }
}
