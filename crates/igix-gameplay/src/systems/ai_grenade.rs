//! Authored AI grenade throw scheduling, ballistic flight and fuse timing.

use crate::player::{CollisionWorld, WorldVector};

use super::ai::AiAgent;
use super::ai_combat::{AiCombatConfig, delay_ticks, deterministic_unit};
use super::ai_types::AiAgentState;

/// 30 Hz reference tick duration used by projectile integration.
const TICK_SECONDS: f64 = 1.0 / 30.0;

/// Recovered `InitializeGrenadePhysicsBody` linear gravitational scale in raw units per tick squared.
const ENGINE_GRENADE_GRAVITY_RAW_PER_TICK_SQUARED: f64 = 44.601;

/// Conversion from engine raw units per 30 Hz tick squared to metres per second squared.
const ENGINE_RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED: f64 = 30.0 * 30.0 / 4096.0;

/// Recovered gravitational acceleration in metres per second squared.
const ENGINE_GRENADE_GRAVITY_METRES_PER_SECOND_SQUARED: f64 =
    ENGINE_GRENADE_GRAVITY_RAW_PER_TICK_SQUARED
        * ENGINE_RAW_TICK_SQUARED_TO_METRES_PER_SECOND_SQUARED;

/// Simplified normal-velocity retention pending the full rigid-body contact solver.
const ENGINE_PROVISIONAL_RESTITUTION: f64 = 0.35;

/// Simplified tangential-velocity retention pending the full rigid-body contact solver.
const ENGINE_PROVISIONAL_FRICTION: f64 = 0.65;

/// Smallest speed treated as a resting grenade when physics data omits final tuning.
const ENGINE_PROVISIONAL_SLEEP_SPEED: f64 = 0.05;

/// Minimum segment hit distance accepted to ignore a start point on a surface.
const MIN_HIT_DISTANCE: f64 = 1.0e-5;

/// Resolved grenade collision parameters from loaded physics definitions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrenadePhysics {
    /// Authored rigid-body mass from the physics primary tuning value.
    ///
    /// The recovered engine uses this for box inertia; the point-mass
    /// ballistic integration is translation-only and mass-independent.
    pub mass: f64,

    /// Gravitational acceleration in metres per second squared.
    pub gravity: f64,

    /// Fraction of normal velocity retained by a bounce.
    pub restitution: f64,

    /// Fraction of tangential velocity retained by a surface impact.
    pub friction: f64,

    /// Collision skin radius in metres.
    pub radius: f64,

    /// Maximum surface impacts before the projectile comes to rest.
    pub max_bounces: u32,

    /// Speed at or below which the projectile is treated as resting.
    pub sleep_speed: f64,
}

impl Default for GrenadePhysics {
    /// Builds provisional engine collision parameters when scripts omit a profile.
    fn default() -> Self {
        Self {
            mass: 0.0,
            gravity: ENGINE_GRENADE_GRAVITY_METRES_PER_SECOND_SQUARED,
            restitution: ENGINE_PROVISIONAL_RESTITUTION,
            friction: ENGINE_PROVISIONAL_FRICTION,
            radius: 0.05,
            max_bounces: 3,
            sleep_speed: ENGINE_PROVISIONAL_SLEEP_SPEED,
        }
    }
}

/// Scheduled grenade explosion emitted when an authored fuse elapses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiGrenadeExplosion {
    /// Actual world position where the fuse expired.
    pub position: WorldVector,
}

impl AiAgent {
    /// Advances authored grenade throw, ballistic flight and fuse timers for one agent tick.
    pub fn advance_grenade(
        &mut self,
        reloading: bool,
        world: &CollisionWorld,
        physics: &GrenadePhysics,
    ) -> Option<AiGrenadeExplosion> {
        if self.state == AiAgentState::Dead {
            return None;
        }

        if self.combat.grenade_state.grenade_cooldown_ticks > 0 {
            self.combat.grenade_state.grenade_cooldown_ticks -= 1;
        }

        if self.combat.grenade_state.grenade_fuse_ticks > 0 {
            step_projectile(self, world, physics);
            self.combat.grenade_state.grenade_fuse_ticks -= 1;

            if self.combat.grenade_state.grenade_fuse_ticks == 0 {
                return detonate(self);
            }

            return None;
        }

        if self.combat.grenade_state.grenade_cooldown_ticks > 0 {
            return None;
        }

        try_schedule_grenade(self, reloading, physics)
    }
}

/// Rolls an authored grenade throw and starts its ballistic projectile and fuse.
fn try_schedule_grenade(
    agent: &mut AiAgent,
    reloading: bool,
    physics: &GrenadePhysics,
) -> Option<AiGrenadeExplosion> {
    let config = agent.combat.weapon_state.config?;
    let target = agent.target.target_position?;
    let probability = throw_probability(&config, reloading);

    if probability <= 0.0 {
        return None;
    }

    let distance = target.minus(agent.position).length();
    let bounds = grenade_distance_bounds(&config);

    if distance < bounds.minimum || distance > bounds.maximum {
        return None;
    }

    let counter = agent.combat.grenade_state.grenade_counter;

    agent.combat.grenade_state.grenade_counter = counter.wrapping_add(1);

    let roll = deterministic_unit(agent.core.id as u32, counter, 0x6EAD);

    if roll > f64::from(probability.clamp(0.0, 1.0)) {
        return None;
    }

    let timings = grenade_timings(&config, agent.core.id as u32, counter);
    let origin = agent.position;
    let velocity = launch_velocity(origin, target, timings.flight_ticks, physics.gravity);

    agent.combat.weapon_state.grenades_thrown =
        agent.combat.weapon_state.grenades_thrown.wrapping_add(1);
    agent.combat.grenade_state.grenade_origin = Some(origin);
    agent.combat.grenade_state.grenade_target = Some(target);
    agent.combat.grenade_state.grenade_position = Some(origin);
    agent.combat.grenade_state.grenade_velocity = Some(velocity);
    agent.combat.grenade_state.grenade_bounces = 0;
    agent.combat.grenade_state.grenade_fuse_total_ticks = timings.fuse_ticks;
    agent.combat.grenade_state.grenade_flight_ticks = timings.flight_ticks;
    agent.combat.grenade_state.grenade_fuse_ticks = timings.fuse_ticks;
    agent.combat.grenade_state.grenade_cooldown_ticks = timings.fuse_ticks;

    None
}

/// Authored minimum and maximum grenade throw distances in metres.
struct GrenadeDistanceBounds {
    /// Clamped minimum throw distance.
    minimum: f64,

    /// Clamped maximum throw distance.
    maximum: f64,
}

/// Resolves authored grenade minimum and maximum throw distances in metres.
fn grenade_distance_bounds(config: &AiCombatConfig) -> GrenadeDistanceBounds {
    let minimum = f64::from(
        config
            .ai_combat_grenade
            .grenade_min_distance_metres
            .max(0.0),
    );
    let maximum = f64::from(
        config
            .ai_combat_grenade
            .grenade_max_distance_metres
            .max(0.0),
    );

    GrenadeDistanceBounds { minimum, maximum }
}

/// Computes initial ballistic velocity that reaches a target at the authored flight time.
fn launch_velocity(
    origin: WorldVector,
    target: WorldVector,
    flight_ticks: i32,
    gravity: f64,
) -> WorldVector {
    let seconds = f64::from(flight_ticks.max(1)) * TICK_SECONDS;
    let delta = target.minus(origin);
    let vertical = (delta.y + 0.5 * gravity * seconds * seconds) / seconds;

    WorldVector::new(delta.x / seconds, vertical, delta.z / seconds)
}

/// Advances one in-flight grenade segment against world collision surfaces.
fn step_projectile(agent: &mut AiAgent, world: &CollisionWorld, physics: &GrenadePhysics) {
    let (Some(mut position), Some(mut velocity)) = (
        agent.combat.grenade_state.grenade_position,
        agent.combat.grenade_state.grenade_velocity,
    ) else {
        return;
    };
    let mut bounces = agent.combat.grenade_state.grenade_bounces;

    step_grenade_projectile(
        &mut position,
        &mut velocity,
        &mut bounces,
        TICK_SECONDS,
        world,
        physics,
    );

    agent.combat.grenade_state.grenade_position = Some(position);
    agent.combat.grenade_state.grenade_velocity = Some(velocity);
    agent.combat.grenade_state.grenade_bounces = bounces;
}

/// Advances one ballistic grenade segment by a timestep and reflects surface hits.
pub fn step_grenade_projectile(
    position: &mut WorldVector,
    velocity: &mut WorldVector,
    bounces: &mut u32,
    dt_seconds: f64,
    world: &CollisionWorld,
    physics: &GrenadePhysics,
) {
    if velocity.length() <= physics.sleep_speed {
        return;
    }

    let gravity = WorldVector::vertical(-physics.gravity.max(0.0));
    let next_velocity = velocity.offset_by(gravity.scale(dt_seconds));
    let next_position = position.offset_by(next_velocity.scale(dt_seconds));

    if let Some(hit) = world
        .segment_hit(*position, next_position)
        .filter(|hit| hit.distance > MIN_HIT_DISTANCE || next_velocity.dot(hit.normal) < 0.0)
    {
        bounce_off_surface(
            position,
            velocity,
            bounces,
            hit.point,
            hit.normal,
            next_velocity,
            physics,
        );
    } else {
        *position = next_position;
        *velocity = next_velocity;
    }
}

/// Reflects projectile velocity off one surface hit and advances its bounce count.
fn bounce_off_surface(
    position: &mut WorldVector,
    velocity: &mut WorldVector,
    bounces: &mut u32,
    point: WorldVector,
    mut normal: WorldVector,
    incoming: WorldVector,
    physics: &GrenadePhysics,
) {
    if normal.dot(incoming) > 0.0 {
        normal = normal.scale(-1.0);
    }

    let normal_speed = incoming.dot(normal);
    let reflected = incoming.minus(normal.scale((1.0 + physics.restitution) * normal_speed));
    let normal_after = normal.scale(reflected.dot(normal));
    let tangent_after = reflected
        .minus(normal_after)
        .scale(physics.friction.clamp(0.0, 1.0));
    let mut bounced = normal_after.offset_by(tangent_after);
    let count = bounces.saturating_add(1);

    *bounces = count;

    if count >= physics.max_bounces.max(1) || bounced.length() <= physics.sleep_speed {
        bounced = WorldVector::ZERO;
    }

    *position = point.offset_by(normal.scale(physics.radius.max(0.0)));
    *velocity = bounced;
}

/// Builds the detonation at the current projectile position and clears flight state.
fn detonate(agent: &mut AiAgent) -> Option<AiGrenadeExplosion> {
    let position = agent.combat.grenade_state.grenade_position.take().or(agent
        .combat
        .grenade_state
        .grenade_target
        .take());

    agent.combat.grenade_state.grenade_origin = None;
    agent.combat.grenade_state.grenade_target = None;
    agent.combat.grenade_state.grenade_velocity = None;
    agent.combat.grenade_state.grenade_bounces = 0;

    position.map(|position| AiGrenadeExplosion { position })
}

impl AiAgent {
    /// Returns the current render-local projectile position for an in-flight grenade.
    #[must_use]
    pub fn grenade_position(&self) -> Option<WorldVector> {
        if self.combat.grenade_state.grenade_fuse_ticks <= 0 {
            return None;
        }

        self.combat.grenade_state.grenade_position
    }
}

/// Computes authored explosion damage with linear falloff beyond the radius.
#[must_use]
pub fn blast_damage_at(distance: f64, radius: f64, falloff: f64, base_damage: f32) -> f32 {
    let base = base_damage.max(0.0);
    let distance = distance.max(0.0);
    let radius = radius.max(0.0);

    if distance <= radius {
        return base;
    }

    if falloff > 0.0 && distance < radius + falloff {
        let fraction = (1.0 - (distance - radius) / falloff).clamp(0.0, 1.0);

        return base * fraction as f32;
    }

    0.0
}

/// Selects throw or throw-while-reloading probability.
fn throw_probability(config: &AiCombatConfig, reloading: bool) -> f32 {
    if reloading {
        config
            .ai_combat_grenade
            .grenade_throw_when_reload_probability
    } else {
        config.ai_combat_grenade.grenade_throw_probability
    }
}

/// Authored grenade flight and total fuse durations converted to 30 Hz ticks.
struct GrenadeTimings {
    /// Ticks from release until the projectile reaches its target position.
    flight_ticks: i32,

    /// Ticks from release until the grenade fuse detonates.
    fuse_ticks: i32,
}

/// Computes authored flight and total fuse durations in 30 Hz ticks.
fn grenade_timings(config: &AiCombatConfig, agent_id: u32, counter: u32) -> GrenadeTimings {
    let fly_roll = deterministic_unit(agent_id, counter, 0xF1E5);
    let explode_roll = deterministic_unit(agent_id, counter, 0xE1E5);
    let fly = f64::from(config.ai_combat_grenade.grenade_min_fly_time_seconds)
        + fly_roll
            * f64::from(
                config
                    .ai_combat_grenade
                    .grenade_random_fly_time_seconds
                    .max(0.0),
            );
    let explode = f64::from(
        config
            .ai_combat_grenade
            .grenade_min_explode_time_seconds
            .max(0.0),
    ) + explode_roll
        * f64::from(
            config
                .ai_combat_grenade
                .grenade_random_explode_time_seconds
                .max(0.0),
        );
    let flight = delay_ticks(fly.max(0.0)).max(1);
    let fuse = delay_ticks(fly.max(0.0) + explode.max(0.0)).max(1);

    GrenadeTimings {
        flight_ticks: flight,
        fuse_ticks: fuse,
    }
}
