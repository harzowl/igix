//! Player-thrown grenade-family ballistic projectiles and explosions.

use std::collections::BTreeMap;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAgentState, AiScriptEventType, GrenadeBodyState, GrenadePhysics, ModelEffectBasis,
    blast_damage_at,
};

use crate::definitions::WeaponDefinition;

use super::GameplaySession;
use super::combat::GrenadeBlast;

/// Maximum ballistic integration substep in seconds.
const GRENADE_SUBSTEP_SECONDS: f64 = 1.0 / 30.0;

/// One player-thrown grenade-family projectile in flight.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerGrenade {
    /// Loaded weapon definition id owning blast and model data.
    weapon_id: i32,

    /// Surface bounces accumulated so far.
    bounces: u32,

    /// Remaining seconds before fuse detonation.
    fuse_seconds: f64,

    /// Whether the physics payload selects flashbang mode.
    flashbang: bool,

    /// Current projectile world position.
    position: WorldVector,

    /// Current projectile world velocity.
    velocity: WorldVector,

    /// Resolved physics profile for this weapon model.
    physics: GrenadePhysics,

    /// Recovered oriented rigid-body state for the projectile.
    body: GrenadeBodyState,
}

/// Resolves one player projectile origin from the loaded gun-model point 2 anchor.
///
/// `GunScriptHandlerEventC` computes weapon firing position from model point 2.
/// Missing anchors fail closed instead of using a synthetic camera offset.
pub(super) fn resolve_weapon_launch_origin(
    weapon_id: i32,
    script_constant: &str,
    camera_position: WorldVector,
    direction: WorldVector,
    launch_points: &BTreeMap<i32, WorldVector>,
) -> Result<WorldVector, GameplayError> {
    let Some(anchor) = launch_points.get(&weapon_id).copied() else {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            script_constant,
            format!("weapon '{script_constant}' has no loaded gun model point 2 firing anchor"),
        ));
    };
    let basis = ModelEffectBasis::from_direction(direction.normalized());

    Ok(camera_position.offset_by(basis.rotate(anchor)))
}

impl GameplaySession {
    /// Launches one authored grenade-family projectile from the loaded firing anchor.
    pub(super) fn launch_player_grenade(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let camera = self.session_camera.last_camera;
        let direction = camera.direction.normalized();
        let origin = resolve_weapon_launch_origin(
            weapon.identity.weapon_id,
            weapon.identity.script_constant.as_str(),
            camera.position,
            direction,
            &self.session_runtime.model_geometry.weapon_launch_points,
        )?;
        let velocity = direction.scale(f64::from(weapon.ballistics.muzzle_velocity.max(0.0)));
        let physics = self.grenade_physics_for_weapon(weapon)?;
        let flashbang = self
            .session_definitions
            .definitions
            .grenade_explosion_mode(weapon)?
            == crate::definitions::physics::GrenadeExplosionMode::Flashbang;
        let fuse_seconds = self
            .session_definitions
            .definitions
            .grenade_fuse_seconds_for_weapon(weapon)?;

        self.state
            .dynamic_state
            .player_grenades
            .push(PlayerGrenade {
                weapon_id: weapon.identity.weapon_id,
                bounces: 0,
                fuse_seconds,
                flashbang,
                position: origin,
                velocity,
                body: GrenadeBodyState::new(origin, velocity),
                physics,
            });

        Ok(())
    }

    /// Advances all player grenades and detonations.
    pub(super) fn advance_player_grenades(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        if !delta_seconds.is_finite()
            || delta_seconds <= 0.0
            || self.state.dynamic_state.player_grenades.is_empty()
        {
            return Ok(());
        }

        let grenades = std::mem::take(&mut self.state.dynamic_state.player_grenades);
        let mut remaining_grenades = Vec::with_capacity(grenades.len());
        let mut grenades = grenades.into_iter();

        while let Some(mut grenade) = grenades.next() {
            let mut remaining = delta_seconds;
            let mut exploded = false;

            while remaining > 1.0e-6 && !exploded {
                let dt = remaining.min(GRENADE_SUBSTEP_SECONDS);

                remaining -= dt;
                grenade.fuse_seconds -= dt;

                match grenade.body.advance(dt, world, &grenade.physics) {
                    Ok(()) => {
                        grenade.position = grenade.body.position();
                        grenade.velocity = grenade.body.velocity();
                        grenade.bounces = grenade.body.bounces();
                    }
                    Err(error) if error.kind() == GameplayErrorKind::UnsupportedBehavior => {
                        tracing::error!(%error, "player grenade contact failed closed");
                        exploded = true;

                        break;
                    }
                    Err(error) => {
                        remaining_grenades.push(grenade);
                        remaining_grenades.extend(grenades);
                        self.state.dynamic_state.player_grenades = remaining_grenades;

                        return Err(error);
                    }
                }

                if grenade.fuse_seconds <= 0.0 {
                    self.detonate_player_grenade(&grenade)?;
                    exploded = true;
                }
            }

            if !exploded {
                remaining_grenades.push(grenade);
            }
        }

        self.state.dynamic_state.player_grenades = remaining_grenades;

        Ok(())
    }

    /// Detonates one player grenade with authored blast radius, falloff and damage.
    fn detonate_player_grenade(&mut self, grenade: &PlayerGrenade) -> Result<(), GameplayError> {
        let Some(weapon) = self
            .session_definitions
            .definitions
            .weapon_by_id(grenade.weapon_id)
        else {
            return Ok(());
        };
        let blast = self
            .session_definitions
            .definitions
            .grenade_blast_for_weapon(weapon)?;
        let event_type = if grenade.flashbang {
            AiScriptEventType::Flashbang
        } else {
            AiScriptEventType::Explosion
        };

        self.apply_player_explosion(grenade.position, blast, event_type)
    }

    /// Applies one player explosion effect, blast damage and AI script event.
    pub(super) fn apply_player_explosion(
        &mut self,
        position: WorldVector,
        blast: GrenadeBlast,
        event_type: AiScriptEventType,
    ) -> Result<(), GameplayError> {
        self.spawn_blast_explosion_event(position, &blast);

        let hits: Vec<(usize, f32)> = self
            .state
            .dynamic_state
            .ai
            .iter()
            .enumerate()
            .filter_map(|(index, agent)| {
                if agent.state == AiAgentState::Dead {
                    return None;
                }

                let distance = agent.position.minus(position).length();
                let damage =
                    blast_damage_at(distance, blast.radius, blast.falloff, blast.damage_factor);

                (damage > 0.0).then_some((index, damage))
            })
            .collect();

        for (index, damage) in hits {
            self.damage_ai_agent(index, damage, position)?;
        }

        let distance = self
            .session_player
            .player
            .position()
            .minus(position)
            .length();
        let damage = blast_damage_at(distance, blast.radius, blast.falloff, blast.damage_factor);

        if damage > 0.0 {
            self.session_player.player.apply_damage(damage);
        }

        let living: Vec<usize> = self
            .state
            .dynamic_state
            .ai
            .iter()
            .enumerate()
            .filter(|(_, agent)| agent.state != AiAgentState::Dead)
            .map(|(index, _)| index)
            .collect();

        for index in living {
            let _ = self.dispatch_ai_event(index, event_type, position)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::error::GameplayErrorKind;
    use crate::player::WorldVector;

    use super::resolve_weapon_launch_origin;

    #[test]
    fn launch_origin_consumes_loaded_point_two_and_fails_closed_when_missing() {
        let anchor = WorldVector::new(0.4, -0.25, 0.6);
        let points = BTreeMap::from([(7, anchor)]);
        let origin = resolve_weapon_launch_origin(
            7,
            "WEAPON_ID_GRENADE",
            WorldVector::new(1.0, 2.0, 3.0),
            WorldVector::Z_AXIS.scale(-1.0),
            &points,
        )
        .expect("loaded launch anchor");

        assert!((origin.x - 1.4).abs() < 1.0e-9);
        assert!((origin.y - 1.75).abs() < 1.0e-9);
        assert!((origin.z - 3.6).abs() < 1.0e-9);

        let error = resolve_weapon_launch_origin(
            7,
            "WEAPON_ID_GRENADE",
            WorldVector::ZERO,
            WorldVector::Z_AXIS.scale(-1.0),
            &BTreeMap::new(),
        )
        .expect_err("missing launch anchor must fail closed");

        assert_eq!(error.kind(), GameplayErrorKind::InvalidValue);
        assert!(error.reason().contains("point 2"), "{}", error.reason());
    }
}
