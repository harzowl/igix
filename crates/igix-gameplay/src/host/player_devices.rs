//! Player proximity mines and direct-flight missile projectiles.

use crate::definitions::{WeaponDefinition, WeaponExtra};
use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{AiAgentState, AiScriptEventType, MissileTrailConfig};

use super::GameplaySession;
use super::combat::{
    ENGINE_MINE_BLAST, ENGINE_MISSILE_BLAST, ENGINE_MISSILE_EXPLOSION_FALLOFF_METRES,
    ENGINE_MISSILE_EXPLOSION_RADIUS_METRES, GrenadeBlast, required_weapon_real_extra,
};
use super::player_projectiles::resolve_weapon_launch_origin;

/// Maximum device integration substep in seconds.
const DEVICE_SUBSTEP_SECONDS: f64 = 1.0 / 30.0;

/// Converts one missile muzzle-velocity field into metres per second.
const MISSILE_MUZZLE_UNITS_PER_SECOND: f64 = 30.0;

/// Loaded proximity-mine behavior profile from weapon extras.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MineProfile {
    /// Seconds before the mine arms after placement.
    arming_seconds: f64,

    /// Seconds between activation and detonation.
    countdown_seconds: f64,

    /// Target proximity radius that activates the armed mine in metres.
    activate_radius: f64,

    /// Explosion radius in metres.
    explosion_radius: f64,

    /// Blast damage factor from the weapon definition.
    damage_factor: f32,
}

/// Loaded missile behavior profile from weapon fields and physics metadata.
#[derive(Debug, Clone, PartialEq)]
struct MissileProfile {
    /// Direct-flight speed in metres per second.
    speed: f64,

    /// Maximum flight distance in metres.
    max_range: f64,

    /// Explosion radius in metres.
    explosion_radius: f64,

    /// Explosion falloff radius in metres.
    explosion_falloff: f64,

    /// Explosion fragment count.
    fragments: u32,

    /// Explosion fireball count.
    fireballs: u32,

    /// Blast damage factor from the weapon definition.
    damage_factor: f32,

    /// Authored physics-payload sound name.
    sound_name: String,

    /// Loaded authored physics-payload trail configuration.
    trail: Option<MissileTrailConfig>,
}

/// One deployed player proximity mine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerMine {
    /// World position where the mine was placed.
    position: WorldVector,

    /// Loaded behavior profile.
    profile: MineProfile,

    /// Remaining seconds before arming completes.
    arming_remaining: f64,

    /// Remaining countdown after activation, or `None` before activation.
    countdown_remaining: Option<f64>,
}

/// One in-flight player direct-flight missile.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerMissile {
    /// Current world position.
    position: WorldVector,

    /// Normalized flight direction.
    direction: WorldVector,

    /// Direct-flight speed in metres per second.
    speed: f64,

    /// Distance already travelled in metres.
    distance: f64,

    /// Maximum flight distance in metres.
    max_range: f64,

    /// Loaded behavior profile.
    profile: MissileProfile,

    /// Remaining loaded 30 Hz trail emission ticks.
    trail_emission_remaining: f32,

    /// Trail emission interval counter.
    trail_emit_counter: u32,
}

/// Reads one required weapon extra for a mine behavior field.
fn mine_extra(weapon: &WeaponDefinition, name: &str) -> Result<f64, GameplayError> {
    required_weapon_real_extra(weapon, name).map(f64::from)
}

/// Reports whether a weapon carries one authored projectile task-type token.
fn has_projectile_task(weapon: &WeaponDefinition, expected: &str) -> bool {
    weapon
        .projectile_task_type
        .name()
        .is_some_and(|task| task.eq_ignore_ascii_case(expected))
}

impl GameplaySession {
    /// Places one proximity mine at the player's current feet when authored metadata exists.
    pub(super) fn launch_player_mine(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let Some(profile) = mine_profile(weapon)? else {
            return Ok(());
        };

        self.state.dynamic_state.player_mines.push(PlayerMine {
            position: self.session_player.player.position(),
            profile,
            arming_remaining: profile.arming_seconds,
            countdown_remaining: None,
        });

        Ok(())
    }

    /// Launches one direct-flight missile from the player camera when authored metadata exists.
    pub(super) fn launch_player_missile(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let Some(profile) = missile_profile(&self.session_definitions.definitions, weapon)? else {
            return Ok(());
        };
        let camera = self.session_camera.last_camera;
        let direction = camera.direction.normalized();
        let position = resolve_weapon_launch_origin(
            weapon.identity.weapon_id,
            weapon.identity.script_constant.as_str(),
            camera.position,
            direction,
            &self.session_runtime.model_geometry.weapon_launch_points,
        )?;

        self.queue_effect_sound(&profile.sound_name, position, false);

        let trail_emission_remaining = profile
            .trail
            .as_ref()
            .map_or(0.0, |trail| trail.emission_ticks);
        self.state
            .dynamic_state
            .player_missiles
            .push(PlayerMissile {
                position,
                direction,
                speed: profile.speed,
                distance: 0.0,
                max_range: profile.max_range,
                profile,
                trail_emission_remaining,
                trail_emit_counter: 0,
            });

        Ok(())
    }

    /// Advances armed proximity mines and all in-flight player missiles.
    pub(super) fn advance_player_devices(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Ok(());
        }

        self.advance_player_mines(delta_seconds)?;
        self.advance_player_missiles(delta_seconds, world)?;
        self.advance_player_m203s(delta_seconds, world)?;

        Ok(())
    }

    /// Advances mine arming, activation countdown and detonation.
    fn advance_player_mines(&mut self, delta_seconds: f64) -> Result<(), GameplayError> {
        let mines = std::mem::take(&mut self.state.dynamic_state.player_mines);
        let mut remaining_mines = Vec::with_capacity(mines.len());

        for mut mine in mines {
            if mine.arming_remaining > 0.0 {
                mine.arming_remaining -= delta_seconds;

                if mine.arming_remaining > 0.0 {
                    remaining_mines.push(mine);

                    continue;
                }
            }

            if mine.countdown_remaining.is_none() && self.mine_triggered(&mine) {
                mine.countdown_remaining = Some(mine.profile.countdown_seconds.max(0.0));
            }

            if let Some(countdown) = mine.countdown_remaining.as_mut() {
                *countdown -= delta_seconds;

                if *countdown <= 0.0 {
                    self.detonate_mine(&mine)?;

                    continue;
                }
            }

            remaining_mines.push(mine);
        }

        self.state.dynamic_state.player_mines = remaining_mines;

        Ok(())
    }

    /// Reports whether any living AI or the player is inside a mine's activation radius.
    fn mine_triggered(&self, mine: &PlayerMine) -> bool {
        let radius = mine.profile.activate_radius.max(0.0);
        let player_distance = self
            .session_player
            .player
            .position()
            .minus(mine.position)
            .length();

        if player_distance <= radius {
            return true;
        }

        self.state.dynamic_state.ai.iter().any(|agent| {
            agent.state != AiAgentState::Dead
                && agent.position.minus(mine.position).length() <= radius
        })
    }

    /// Detonates one proximity mine with its loaded explosion radius and weapon damage factor.
    fn detonate_mine(&mut self, mine: &PlayerMine) -> Result<(), GameplayError> {
        let blast = GrenadeBlast {
            radius: mine.profile.explosion_radius,
            falloff: 0.0,
            damage_factor: mine.profile.damage_factor,
            fragments: ENGINE_MINE_BLAST.fragments,
            fireballs: ENGINE_MINE_BLAST.fireballs,
        };

        self.apply_player_explosion(mine.position, blast, AiScriptEventType::Explosion)
    }

    /// Advances direct-flight missiles, smoke trails, world impacts and range expiry.
    fn advance_player_missiles(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let missiles = std::mem::take(&mut self.state.dynamic_state.player_missiles);
        let mut remaining_missiles = Vec::with_capacity(missiles.len());

        for mut missile in missiles {
            let mut remaining = delta_seconds;
            let mut detonated = false;

            while remaining > 1.0e-6 && !detonated {
                let dt = remaining.min(DEVICE_SUBSTEP_SECONDS);

                remaining -= dt;

                let travel = missile.speed * dt;
                let next = missile
                    .position
                    .offset_by(missile.direction.scale(travel.max(0.0)));

                missile.distance += travel.max(0.0);

                if let Some(hit) = world.segment_hit(missile.position, next) {
                    missile.position = hit.point;
                    detonated = true;
                } else {
                    missile.position = next;
                    detonated = missile.distance >= missile.max_range;
                }

                self.advance_missile_trail(&mut missile, dt);

                if detonated {
                    self.detonate_missile(&missile)?;
                }
            }

            if !detonated {
                remaining_missiles.push(missile);
            }
        }

        self.state.dynamic_state.player_missiles = remaining_missiles;

        Ok(())
    }

    /// Advances loaded missile trail emission for one 30 Hz update tick.
    fn advance_missile_trail(&mut self, missile: &mut PlayerMissile, dt: f64) {
        if missile.trail_emission_remaining <= 0.0 {
            return;
        }

        missile.trail_emission_remaining -= 1.0;

        let Some(interval) = missile
            .profile
            .trail
            .as_ref()
            .map(|trail| trail.emit_interval_ticks.max(1))
        else {
            return;
        };

        missile.trail_emit_counter = missile.trail_emit_counter.saturating_add(1);

        if missile.trail_emit_counter < interval {
            return;
        }

        missile.trail_emit_counter = 0;

        let Some(trail) = missile.profile.trail.as_ref() else {
            return;
        };
        let distance = (missile.speed * dt).max(0.0);
        let samples = ((distance / f64::from(trail.sample_spacing_metres)) + 0.5)
            .floor()
            .max(1.0) as u32;

        self.session_effects
            .effects
            .spawn_missile_trail(missile.position, trail, samples);
    }

    /// Detonates one player missile at its current impact or range-expiry position.
    fn detonate_missile(&mut self, missile: &PlayerMissile) -> Result<(), GameplayError> {
        let blast = GrenadeBlast {
            radius: missile.profile.explosion_radius,
            falloff: missile.profile.explosion_falloff,
            damage_factor: missile.profile.damage_factor,
            fragments: missile.profile.fragments,
            fireballs: missile.profile.fireballs,
        };

        self.apply_player_explosion(missile.position, blast, AiScriptEventType::Explosion)
    }
}

/// Reads proximity-mine timing and radius extras from one loaded weapon.
fn mine_profile(weapon: &WeaponDefinition) -> Result<Option<MineProfile>, GameplayError> {
    if !has_projectile_task(weapon, "TASKTYPE_MINE") {
        return Ok(None);
    }

    Ok(Some(MineProfile {
        arming_seconds: mine_extra(weapon, "Proximitymine - Time before arming (seconds)")?,
        countdown_seconds: mine_extra(weapon, "Proximitymine - Countdown time (seconds)")?,
        activate_radius: mine_extra(weapon, "Proximitymine - Activate radius (meters)")?,
        explosion_radius: mine_extra(weapon, "Proximitymine - Explosion radius (meters)")?,
        damage_factor: weapon.identity.damage_factor.max(0.0),
    }))
}

/// Builds one fail-closed missile error tied to its weapon definition.
fn missile_error(
    kind: crate::GameplayErrorKind,
    weapon: &WeaponDefinition,
    reason: String,
) -> GameplayError {
    GameplayError::without_offset(kind, weapon.identity.script_constant.as_str(), reason)
}

/// Resolves the direct-flight missile physics definition named by a weapon extra.
fn missile_physics<'a>(
    definitions: &'a crate::definitions::GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Result<&'a crate::definitions::PhysicsObjectDefinition, GameplayError> {
    let model = extra_text(weapon, "Missile - Model").ok_or_else(|| {
        missile_error(
            crate::GameplayErrorKind::InvalidValue,
            weapon,
            "missile weapon definition is missing its 'Missile - Model' extra".to_owned(),
        )
    })?;

    definitions
        .physics_objects
        .iter()
        .find(|definition| {
            definition
                .task_type
                .as_symbol()
                .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_MISSILE"))
                && definition.spec.model.eq_ignore_ascii_case(model)
        })
        .ok_or_else(|| {
            missile_error(
                crate::GameplayErrorKind::UnknownDefinition,
                weapon,
                format!("missing TASKTYPE_MISSILE physics definition for model '{model}'"),
            )
        })
}

/// Resolves missile physics metadata and weapon flight fields for one launcher.
fn missile_profile(
    definitions: &crate::definitions::GameplayDefinitions,
    weapon: &WeaponDefinition,
) -> Result<Option<MissileProfile>, GameplayError> {
    if !has_projectile_task(weapon, "TASKTYPE_MISSILE") {
        return Ok(None);
    }

    let physics = missile_physics(definitions, weapon)?;
    let physics_payload = physics
        .missile_payload()
        .map_err(|reason| missile_error(crate::GameplayErrorKind::InvalidValue, weapon, reason))?;

    if !physics_payload.missile_type.is_direct() {
        return Ok(None);
    }

    let payload = MissileEffectPayload::resolve(&physics_payload, weapon)?;

    Ok(Some(MissileProfile {
        speed: f64::from(weapon.ballistics.muzzle_velocity.max(0.0))
            * MISSILE_MUZZLE_UNITS_PER_SECOND,
        max_range: f64::from(weapon.presentation.effective_range.max(0.0)),
        explosion_radius: ENGINE_MISSILE_EXPLOSION_RADIUS_METRES,
        explosion_falloff: ENGINE_MISSILE_EXPLOSION_FALLOFF_METRES,
        fragments: ENGINE_MISSILE_BLAST.fragments,
        fireballs: ENGINE_MISSILE_BLAST.fireballs,
        damage_factor: weapon.identity.damage_factor.max(0.0),
        sound_name: payload.sound_name,
        trail: payload.trail,
    }))
}

/// Reads one named text weapon extra.
pub(super) fn extra_text<'a>(weapon: &'a WeaponDefinition, name: &str) -> Option<&'a str> {
    weapon
        .presentation
        .extras
        .iter()
        .find_map(|extra| match extra {
            WeaponExtra::Text { name: key, value } if key.eq_ignore_ascii_case(name) => {
                Some(value.as_str())
            }
            _ => None,
        })
}

mod payload;

use payload::MissileEffectPayload;

#[cfg(test)]
mod tests;
