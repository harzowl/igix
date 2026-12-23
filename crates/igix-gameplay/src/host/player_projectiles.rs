//! Player-thrown grenade-family ballistic projectiles and explosions.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::CollisionWorld;
use crate::player::WorldVector;
use crate::systems::{
    AiAgentState, AiScriptEventType, GrenadePhysics, blast_damage_at, step_grenade_projectile,
};

use crate::definitions::WeaponDefinition;

use super::GameplaySession;
use super::combat::GrenadeBlast;

/// Maximum ballistic integration substep in seconds.
const GRENADE_SUBSTEP_SECONDS: f64 = 1.0 / 30.0;

/// Forward camera offset for the thrown projectile origin in metres.
const PLAYER_GRENADE_LAUNCH_OFFSET: f64 = 0.35;

/// One player-thrown grenade-family projectile in flight.
#[derive(Debug, Clone, Copy, PartialEq)]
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
}

impl GameplaySession {
    /// Launches one authored grenade-family projectile from the player's camera.
    pub(super) fn launch_player_grenade(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let camera = self.session_camera.last_camera;
        let direction = camera.direction.normalized();
        let origin = camera
            .position
            .offset_by(direction.scale(PLAYER_GRENADE_LAUNCH_OFFSET));
        let velocity = direction.scale(f64::from(weapon.ballistics.muzzle_velocity.max(0.0)));
        let physics = self
            .session_definitions
            .definitions
            .grenade_physics_for_weapon(weapon)?;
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

                match step_grenade_projectile(
                    &mut grenade.position,
                    &mut grenade.velocity,
                    dt,
                    world,
                    &grenade.physics,
                ) {
                    Ok(()) => {}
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
