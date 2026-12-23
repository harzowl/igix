//! Player M16A2 M203 alternate-fire projectiles and explosions.

use crate::definitions::WeaponDefinition;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{
    ActorTarget, AiScriptEventType, EffectSprite, ModelEffectBasis, ModelEffectDescriptor,
};

use super::GameplaySession;
use super::combat::{GrenadeBlast, required_weapon_real_extra};
use super::player_devices::extra_text;

/// Authored script constant for M203 reserve ammunition.
const M203_AMMO_CONSTANT: &str = "AMMO_ID_M203";

/// Converts loaded `M203 - Muzzle velocity (km/h)` values into metres per second.
const M203_KMH_TO_METRES_PER_SECOND: f64 = 1000.0 / 3600.0;

/// Engine gravity subtraction per M203 update tick in raw units per tick squared.
const ENGINE_M203_GRAVITY_RAW_PER_TICK_SQUARED: f64 = 35.68071;

/// Converts raw gravity per 30 Hz tick squared into metres per second squared.
const ENGINE_M203_RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED: f64 = 30.0 * 30.0 / 4096.0;

/// Engine M203 ballistic gravitational acceleration in metres per second squared.
const ENGINE_M203_GRAVITY_METRES_PER_SECOND_SQUARED: f64 = ENGINE_M203_GRAVITY_RAW_PER_TICK_SQUARED
    * ENGINE_M203_RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

/// Engine M203 velocity retention factor applied on each 30 Hz update tick.
const ENGINE_M203_VELOCITY_DAMPING_PER_TICK: f64 = 0.995;

/// Engine 30 Hz simulation tick rate used by M203 ballistic integration.
const ENGINE_M203_TICK_RATE_HZ: f64 = 30.0;

/// Maximum ballistic integration substep in seconds.
const M203_SUBSTEP_SECONDS: f64 = 1.0 / 30.0;

/// Engine M203 explosion fragment count passed to `CreateRandomizedExplosion0Task`.
const ENGINE_M203_BLAST_FRAGMENTS: u32 = 3;

/// Engine M203 explosion fireball count passed to `CreateRandomizedExplosion0Task`.
const ENGINE_M203_BLAST_FIREBALLS: u32 = 1;

/// Engine M203 trail smoke sprite resource.
const ENGINE_M203_TRAIL_SPRITE: EffectSprite = EffectSprite::SmokeSpriteOne;

/// Engine M203 launch sound definition name.
const ENGINE_M203_LAUNCH_SOUND: &str = "m203_launch_1";

/// Loaded M203 launcher profile resolved from weapon extras.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct M203Profile {
    /// Initial projectile speed in metres per second.
    pub(super) muzzle_speed: f64,

    /// Loaded blast radius, falloff, damage peak and fragment budgets.
    pub(super) blast: GrenadeBlast,

    /// Loaded `M203 - Model` projectile model stem.
    pub(super) model_name: String,
}

/// One in-flight player M203 projectile.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerM203Projectile {
    /// Current world position in metres.
    pub(super) position: WorldVector,

    /// Current world velocity in metres per second.
    pub(super) velocity: WorldVector,

    /// Launch model basis held by the recovered M203 task transform.
    pub(super) basis: ModelEffectBasis,

    /// Loaded launcher profile used for detonation.
    pub(super) profile: M203Profile,
}

impl PlayerM203Projectile {
    /// Advances one ballistic step and returns the previous position.
    fn advance_step(&mut self, delta_seconds: f64) -> WorldVector {
        let previous = self.position;
        let damping =
            ENGINE_M203_VELOCITY_DAMPING_PER_TICK.powf(delta_seconds * ENGINE_M203_TICK_RATE_HZ);
        let vertical_step = ENGINE_M203_GRAVITY_METRES_PER_SECOND_SQUARED * delta_seconds;

        self.velocity = WorldVector::new(
            self.velocity.x * damping,
            (self.velocity.y - vertical_step) * damping,
            self.velocity.z * damping,
        );
        self.position = self.position.offset_by(self.velocity.scale(delta_seconds));

        previous
    }
}

/// Nearest loaded actor-bounds impact along one M203 substep segment.
struct ActorBoundsHit {
    /// Distance from the substep start in metres.
    distance: f64,

    /// World-space entry point on the actor bounds sphere.
    point: WorldVector,
}

/// Reads one required positive finite M203 numeric extra.
fn required_positive_extra(weapon: &WeaponDefinition, name: &str) -> Result<f64, GameplayError> {
    let value = f64::from(required_weapon_real_extra(weapon, name)?);

    if value.is_finite() && value > 0.0 {
        return Ok(value);
    }

    Err(GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        weapon.identity.script_constant.as_str(),
        format!("weapon '{name}' extra must be finite and positive, found {value}"),
    ))
}

/// Reads one required non-empty M203 text extra.
fn required_text_extra<'a>(
    weapon: &'a WeaponDefinition,
    name: &str,
) -> Result<&'a str, GameplayError> {
    extra_text(weapon, name)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                format!("weapon definition is missing required non-empty '{name}' extra"),
            )
        })
}

impl M203Profile {
    /// Resolves one loaded M203 launcher profile when the weapon has `TASKTYPE_GUNM16A2`.
    pub(super) fn resolve(weapon: &WeaponDefinition) -> Result<Option<Self>, GameplayError> {
        let has_launcher_task = weapon
            .weapon_task_type
            .name()
            .is_some_and(|task| task.eq_ignore_ascii_case("TASKTYPE_GUNM16A2"));

        if !has_launcher_task {
            return Ok(None);
        }

        let muzzle_speed = required_positive_extra(weapon, "M203 - Muzzle velocity (km/h)")?
            * M203_KMH_TO_METRES_PER_SECOND;
        let explosion_radius = required_positive_extra(weapon, "M203 - Explosion radius (meters)")?;
        let activate_radius = required_positive_extra(weapon, "M203 - Activate radius (meters)")?;

        let model_name = required_text_extra(weapon, "M203 - Model")?.to_owned();

        Ok(Some(Self {
            muzzle_speed,
            blast: GrenadeBlast {
                radius: explosion_radius,
                falloff: 0.0,
                damage_factor: activate_radius as f32,
                fragments: ENGINE_M203_BLAST_FRAGMENTS,
                fireballs: ENGINE_M203_BLAST_FIREBALLS,
            },
            model_name,
        }))
    }
}

impl GameplaySession {
    /// Fires one M203 projectile from loaded weapon extras and reserve ammunition.
    pub(super) fn fire_player_m203(
        &mut self,
        weapon: &WeaponDefinition,
    ) -> Result<(), GameplayError> {
        let Some(profile) = M203Profile::resolve(weapon)? else {
            return Ok(());
        };
        let ammo_id = self
            .session_definitions
            .definitions
            .ammo_by_script_constant(M203_AMMO_CONSTANT)
            .map(|ammo| ammo.ammo_id)
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::UnknownDefinition,
                    "ammo definitions",
                    format!("missing {M203_AMMO_CONSTANT} definition for M203 secondary fire"),
                )
            })?;

        if !self
            .session_runtime
            .player_combat
            .take_reserve_ammo(ammo_id)
        {
            return Ok(());
        }

        let camera = self.session_camera.last_camera;
        let direction = camera.direction.normalized();

        self.queue_effect_sound(ENGINE_M203_LAUNCH_SOUND, camera.position, false);

        let basis = ModelEffectBasis::from_direction(direction);

        self.session_runtime
            .player_combat
            .push_m203_projectile(PlayerM203Projectile {
                position: camera.position,
                velocity: direction.scale(profile.muzzle_speed),
                basis,
                profile,
            });

        Ok(())
    }

    /// Builds transient model descriptors for active M203 projectiles.
    pub(super) fn m203_model_descriptors(&self) -> Vec<ModelEffectDescriptor> {
        self.session_runtime
            .player_combat
            .m203_projectiles()
            .iter()
            .map(|projectile| ModelEffectDescriptor {
                model_name: projectile.profile.model_name.clone(),
                position: projectile.position,
                basis: projectile.basis,
            })
            .collect()
    }

    /// Advances all in-flight M203 projectiles and detonates on world impact.
    pub(super) fn advance_player_m203s(
        &mut self,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let valid_delta = delta_seconds.is_finite() && delta_seconds > 0.0;

        if !valid_delta {
            return Ok(());
        }

        let projectiles = self.session_runtime.player_combat.take_m203_projectiles();
        let mut remaining = Vec::with_capacity(projectiles.len());

        for projectile in projectiles {
            if let Some(projectile) = self.advance_one_m203(projectile, delta_seconds, world)? {
                remaining.push(projectile);
            }
        }

        self.session_runtime
            .player_combat
            .restore_m203_projectiles(remaining);

        Ok(())
    }

    /// Advances one M203 projectile in fixed substeps until impact or frame end.
    fn advance_one_m203(
        &mut self,
        mut projectile: PlayerM203Projectile,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<Option<PlayerM203Projectile>, GameplayError> {
        let mut remaining = delta_seconds;
        let targets = self.player_hitscan_targets()?;

        while remaining > 1.0e-6 {
            let dt = remaining.min(M203_SUBSTEP_SECONDS);
            remaining -= dt;

            let previous = projectile.advance_step(dt);
            let impact = m203_impact_point(previous, projectile.position, world, &targets);

            if let Some(point) = impact {
                self.session_effects
                    .effects
                    .spawn_trail_puff(point, ENGINE_M203_TRAIL_SPRITE);
                self.apply_player_explosion(
                    point,
                    projectile.profile.blast,
                    AiScriptEventType::Explosion,
                )?;

                return Ok(None);
            }

            self.session_effects
                .effects
                .spawn_trail_puff(projectile.position, ENGINE_M203_TRAIL_SPRITE);
        }

        Ok(Some(projectile))
    }
}

/// Returns the nearest world-surface or loaded actor-bounds impact along one substep.
fn m203_impact_point(
    start: WorldVector,
    end: WorldVector,
    world: &CollisionWorld,
    targets: &[ActorTarget],
) -> Option<WorldVector> {
    let world_hit = world
        .segment_hit(start, end)
        .map(|hit| (hit.distance, hit.point));
    let actor_hit = nearest_actor_bounds_hit(start, end, targets);

    match (world_hit, actor_hit) {
        (Some((world_distance, world_point)), Some(hit)) if world_distance <= hit.distance => {
            Some(world_point)
        }
        (_, Some(hit)) => Some(hit.point),
        (Some((_, point)), None) => Some(point),
        (None, None) => None,
    }
}

/// Finds the nearest entry point on one loaded actor bounds sphere along a segment.
fn nearest_actor_bounds_hit(
    start: WorldVector,
    end: WorldVector,
    targets: &[ActorTarget],
) -> Option<ActorBoundsHit> {
    let delta = end.minus(start);
    let length = delta.length();

    if length <= f64::EPSILON {
        return None;
    }

    let direction = delta.scale(1.0 / length);
    let mut nearest: Option<ActorBoundsHit> = None;

    for target in targets {
        let offset = target.center.minus(start);
        let projection = offset.dot(direction);
        let closest = start.offset_by(direction.scale(projection));
        let perpendicular = target.center.minus(closest).length();

        if perpendicular > target.radius {
            continue;
        }

        let half_chord = (target.radius * target.radius - perpendicular * perpendicular).sqrt();

        if projection + half_chord < 0.0 {
            continue;
        }

        let entry = (projection - half_chord).max(0.0);

        if entry > length {
            continue;
        }

        if nearest.as_ref().is_none_or(|best| entry < best.distance) {
            nearest = Some(ActorBoundsHit {
                distance: entry,
                point: start.offset_by(direction.scale(entry)),
            });
        }
    }

    nearest
}
