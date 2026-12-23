//! Authored AI grenade throw scheduling, ballistic flight and fuse timing.

use crate::error::GameplayError;
use crate::player::{CollisionWorld, WorldVector};

use super::ai::AiAgent;
use super::ai_combat::{AiCombatConfig, delay_ticks, deterministic_unit};
use super::ai_types::AiAgentState;
use super::grenade_body::GrenadeBodyState;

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

/// Converts a raw engine speed unit per tick into metres per second.
pub(crate) const ENGINE_RAW_SPEED_PER_TICK_TO_METRES_PER_SECOND: f64 = 30.0 / 4096.0;

/// One loaded grenade contact point in model-local render-space metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrenadeContactPoint {
    /// Model-local magic-vertex position in metres.
    pub local_position: WorldVector,

    /// Authored point restitution from `DefinePhysicsObjType` contact point `vBounceFactor`.
    pub restitution: f32,

    /// Authored generic contact friction from `DefinePhysicsObjType` contact point `vFrictionY`.
    pub friction: f32,
}

/// Loaded grenade rigid-body box dimensions in render-space metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GrenadeBoxDimensions {
    /// Box extent along render-space X.
    pub x: f64,

    /// Box extent along render-space Y.
    pub y: f64,

    /// Box extent along render-space Z.
    pub z: f64,
}

/// Inverse box inertia diagonal in recovered raw-unit axes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct InverseInertia {
    /// Inverse inertia around the model-local X axis.
    pub(crate) x: f32,

    /// Inverse inertia around the model-local Y axis.
    pub(crate) y: f32,

    /// Inverse inertia around the model-local Z axis.
    pub(crate) z: f32,
}

/// Resolved grenade collision parameters from loaded physics definitions.
#[derive(Debug, Clone, PartialEq)]
pub struct GrenadePhysics {
    /// Authored rigid-body mass from the physics primary tuning value.
    pub mass: f64,

    /// Gravitational acceleration in metres per second squared.
    pub gravity: f64,

    /// Collision skin radius in metres.
    pub radius: f64,

    /// Recovered body-speed rest threshold in metres per second.
    ///
    /// Converted from `DefinePhysicsObjType` penultimate tuning stored in the
    /// recovered `PhysicsObjModelData.restSpeedThreshold` field at `+0x2cc`.
    pub rest_speed_threshold: f64,

    /// Recovered contact-speed squared rest threshold in metres squared per second squared.
    ///
    /// Converted from `DefinePhysicsObjType` final tuning stored in the
    /// recovered `PhysicsObjModelData.restEnergyThreshold` field at `+0x2d0`.
    pub rest_energy_threshold: f64,

    /// Body box dimensions in render-space metres.
    ///
    /// Loaded from the authored physics size and converted from the recovered
    /// Z-up model axes into render-space Y-up axes.
    pub dimensions: GrenadeBoxDimensions,

    /// Loaded model magic-vertex contact points used by the rigid-body solver.
    pub contact_points: Vec<GrenadeContactPoint>,
}

impl Default for GrenadePhysics {
    /// Builds the recovered gravity defaults used by tests without a loaded profile.
    fn default() -> Self {
        Self {
            mass: 0.0,
            gravity: ENGINE_GRENADE_GRAVITY_METRES_PER_SECOND_SQUARED,
            radius: 0.0,
            rest_speed_threshold: 0.0,
            rest_energy_threshold: 0.0,
            dimensions: GrenadeBoxDimensions::default(),
            contact_points: Vec::new(),
        }
    }
}

impl GrenadePhysics {
    /// Reports whether the recovered physics rest thresholds consider a point resting.
    ///
    /// `CheckPhysicsObjSettled` requires both body speed below
    /// `restSpeedThreshold` and contact velocity squared below
    /// `restEnergyThreshold`. With no authored profile loaded the point path
    /// only stops exact zero speed.
    #[must_use]
    pub fn is_at_rest(&self, speed_metres_per_second: f64) -> bool {
        if self.has_rest_thresholds() {
            speed_metres_per_second < self.rest_speed_threshold
                && speed_metres_per_second * speed_metres_per_second < self.rest_energy_threshold
        } else {
            speed_metres_per_second <= f64::EPSILON
        }
    }

    /// Reports whether the loaded profile carries complete rigid-body contact geometry.
    pub(crate) fn has_rigid_body_geometry(&self) -> bool {
        let dimensions = self.dimensions;

        self.mass.is_finite()
            && self.mass > 0.0
            && self.gravity.is_finite()
            && self.gravity >= 0.0
            && dimensions.x.is_finite()
            && dimensions.x > 0.0
            && dimensions.y.is_finite()
            && dimensions.y > 0.0
            && dimensions.z.is_finite()
            && dimensions.z > 0.0
            && !self.contact_points.is_empty()
    }

    /// Reports whether either recovered rest threshold was loaded.
    pub(crate) fn has_rest_thresholds(&self) -> bool {
        self.rest_speed_threshold > 0.0 || self.rest_energy_threshold > 0.0
    }

    /// Returns the inverse body mass in recovered physics units.
    pub(crate) fn inverse_mass(&self) -> f32 {
        (1.0 / self.mass) as f32
    }

    /// Returns the inverse box inertia diagonal in recovered raw-unit axes.
    pub(crate) fn box_inverse_inertia(&self) -> InverseInertia {
        const RAW_UNITS_PER_METRE: f64 = 4096.0;
        const BOX_INERTIA_FACTOR: f32 = 0.083_333_336;

        let a = (self.dimensions.x * RAW_UNITS_PER_METRE) as f32;
        let b = (self.dimensions.y * RAW_UNITS_PER_METRE) as f32;
        let c = (self.dimensions.z * RAW_UNITS_PER_METRE) as f32;
        let a2 = a * a;
        let b2 = b * b;
        let c2 = c * c;
        let mass = self.mass as f32;
        let inertia_z = (b2 + a2) * mass * BOX_INERTIA_FACTOR;
        let inertia_y = (c2 + a2) * mass * BOX_INERTIA_FACTOR;
        let inertia_x = (c2 + b2) * mass * BOX_INERTIA_FACTOR;

        InverseInertia {
            x: 1.0 / inertia_x,
            y: 1.0 / inertia_y,
            z: 1.0 / inertia_z,
        }
    }

    /// Returns the loaded final tuning as the raw angular rest threshold squared.
    pub(crate) fn rest_spin_speed_squared_raw(&self) -> f32 {
        const RAW_SPEED_TO_METRES: f64 = 30.0 / 4096.0;

        let raw_squared = RAW_SPEED_TO_METRES * RAW_SPEED_TO_METRES;

        (self.rest_energy_threshold / raw_squared) as f32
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
    ) -> Result<Option<AiGrenadeExplosion>, GameplayError> {
        if self.state == AiAgentState::Dead {
            return Ok(None);
        }

        if self.combat.grenade_state.grenade_cooldown_ticks > 0 {
            self.combat.grenade_state.grenade_cooldown_ticks -= 1;
        }

        if self.combat.grenade_state.grenade_fuse_ticks > 0 {
            step_projectile(self, world, physics)?;
            self.combat.grenade_state.grenade_fuse_ticks -= 1;

            if self.combat.grenade_state.grenade_fuse_ticks == 0 {
                return Ok(detonate(self));
            }

            return Ok(None);
        }

        if self.combat.grenade_state.grenade_cooldown_ticks > 0 {
            return Ok(None);
        }

        Ok(try_schedule_grenade(self, reloading, physics))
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

    start_grenade_flight(agent, origin, target, velocity, timings);

    None
}

/// Stores one newly launched grenade flight and fuse state on its agent.
fn start_grenade_flight(
    agent: &mut AiAgent,
    origin: WorldVector,
    target: WorldVector,
    velocity: WorldVector,
    timings: GrenadeTimings,
) {
    agent.combat.weapon_state.grenades_thrown =
        agent.combat.weapon_state.grenades_thrown.wrapping_add(1);

    let state = &mut agent.combat.grenade_state;

    state.grenade_origin = Some(origin);
    state.grenade_target = Some(target);
    state.grenade_position = Some(origin);
    state.grenade_velocity = Some(velocity);
    state.grenade_body = Some(GrenadeBodyState::new(origin, velocity));
    state.grenade_bounces = 0;
    state.grenade_fuse_total_ticks = timings.fuse_ticks;
    state.grenade_flight_ticks = timings.flight_ticks;
    state.grenade_fuse_ticks = timings.fuse_ticks;
    state.grenade_cooldown_ticks = timings.fuse_ticks;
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
fn step_projectile(
    agent: &mut AiAgent,
    world: &CollisionWorld,
    physics: &GrenadePhysics,
) -> Result<(), GameplayError> {
    let (Some(position), Some(velocity)) = (
        agent.combat.grenade_state.grenade_position,
        agent.combat.grenade_state.grenade_velocity,
    ) else {
        return Ok(());
    };
    let mut body = agent
        .combat
        .grenade_state
        .grenade_body
        .unwrap_or_else(|| GrenadeBodyState::new(position, velocity));

    body.advance(TICK_SECONDS, world, physics)?;

    agent.combat.grenade_state.grenade_body = Some(body);
    agent.combat.grenade_state.grenade_position = Some(body.position());
    agent.combat.grenade_state.grenade_velocity = Some(body.velocity());
    agent.combat.grenade_state.grenade_bounces = body.bounces();

    Ok(())
}

/// Advances one grenade projectile through the recovered rigid-body contact solver.
///
/// Loaded profiles step the oriented box with per-contact magic-vertex points,
/// authored restitution/friction and fixed 30 Hz integration. A profile without
/// loaded rigid-body contact geometry uses the ballistic fallback and fails
/// closed if it meets a surface because no contact response is available.
pub fn step_grenade_projectile(
    position: &mut WorldVector,
    velocity: &mut WorldVector,
    dt_seconds: f64,
    world: &CollisionWorld,
    physics: &GrenadePhysics,
) -> Result<(), GameplayError> {
    let mut body = GrenadeBodyState::new(*position, *velocity);

    body.advance(dt_seconds, world, physics)?;
    *position = body.position();
    *velocity = body.velocity();

    Ok(())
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
    agent.combat.grenade_state.grenade_body = None;
    agent.combat.grenade_state.grenade_bounces = 0;

    position.map(|position| AiGrenadeExplosion { position })
}

impl AiAgent {
    /// Removes an in-flight grenade after a fail-closed contact rejection.
    pub fn cancel_grenade(&mut self) {
        self.combat.grenade_state.grenade_fuse_ticks = 0;
        self.combat.grenade_state.grenade_cooldown_ticks = 0;
        self.combat.grenade_state.grenade_target = None;
        self.combat.grenade_state.grenade_origin = None;
        self.combat.grenade_state.grenade_fuse_total_ticks = 0;
        self.combat.grenade_state.grenade_flight_ticks = 0;
        self.combat.grenade_state.grenade_position = None;
        self.combat.grenade_state.grenade_velocity = None;
        self.combat.grenade_state.grenade_body = None;
        self.combat.grenade_state.grenade_bounces = 0;
    }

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
