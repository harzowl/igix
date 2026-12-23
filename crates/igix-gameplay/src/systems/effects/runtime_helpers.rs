//! Particle, tracer, impact and decal stepping helpers for the effect runtime.

use super::config::{
    MISSILE_TRAIL_ALPHA_MIN, MISSILE_TRAIL_ALPHA_RANGE, MISSILE_TRAIL_COLOUR,
    MISSILE_TRAIL_DELAY_TICKS_PER_SECOND, MISSILE_TRAIL_LIFE_FACTOR_MIN,
    MISSILE_TRAIL_LIFE_FACTOR_RANGE, MISSILE_TRAIL_SPIN_STEP, MissileTrailConfig, SmokeConfig,
};
use super::types::{ImpactBurst, ImpactDecal, ShotTracer, SpriteParticle};
use crate::player::WorldVector;
use crate::random::PseudoRandomState;

impl SpriteParticle {
    /// Spawns one deterministic smoke particle from authored configuration.
    pub(super) fn spawn_smoke(
        emitter_id: i32,
        position: WorldVector,
        config: &SmokeConfig,
        random: &mut PseudoRandomState,
    ) -> Self {
        let radius = config.smoke_core.radius.max(0.0) as f64;
        let spawn_angle = random.next_unit() * std::f64::consts::TAU;
        let spawn_radius = radius * random.next_unit().sqrt();
        let spawn_position = position.offset_by(WorldVector::horizontal(
            spawn_radius * spawn_angle.cos(),
            spawn_radius * spawn_angle.sin(),
        ));

        let speed = f64::from(
            config.smoke_min.min_velocity
                + ((config.smoke_max.max_velocity - config.smoke_min.min_velocity).max(0.0)
                    * random.next_unit() as f32),
        );
        let azimuth = random.next_unit() * std::f64::consts::TAU;
        let spread =
            (random.next_unit() as f32 * config.smoke_max.max_random_angle.max(0.0)) as f64;
        let (sin_spread, cos_spread) = spread.sin_cos();
        let velocity = rotate_cone(
            WorldVector::new(
                sin_spread * azimuth.cos(),
                cos_spread,
                sin_spread * azimuth.sin(),
            ),
            f64::from(config.smoke_core.alpha),
            f64::from(config.smoke_core.gamma),
        )
        .scale(speed);

        let lifetime = smoke_lifetime(config);
        let rotation_speed = smoke_rotation_speed(config, random);

        Self {
            timing_state: crate::systems::effects::types::SpriteParticleTimingState {
                emitter_id,
                age_ticks: 0,
                age_fraction: 0.0,
                hold_ticks: lifetime.hold_ticks,
                fade_ticks: lifetime.fade_ticks,
                life_ticks: lifetime.life_ticks,
                frame: 0,
                size: config.smoke_particle.particle_size.max(0.0),
                base_size: config.smoke_particle.particle_size.max(0.0),
                size_delta: config.smoke_particle.particle_size_delta.max(0.0),
                rotation: 0.0,
                rotation_speed,
            },
            position: spawn_position,
            velocity,
            sprite: config.sprite,
            colour: config.colour,
            fade_mode: config.fade_mode,
            alpha_state: crate::systems::effects::types::SpriteParticleAlphaState {
                base_alpha: config.smoke_core.intensity.clamp(0.0, 1.0),
                alpha: config.smoke_core.intensity.clamp(0.0, 1.0),
            },
            min_screen_half_pixels: None,
        }
    }

    /// Spawns one deterministic missile-trail particle from authored physics values.
    pub(super) fn spawn_missile_trail(
        emitter_id: i32,
        position: WorldVector,
        config: &MissileTrailConfig,
        random: &mut PseudoRandomState,
    ) -> Self {
        let life_factor = MISSILE_TRAIL_LIFE_FACTOR_MIN
            + random.next_unit() as f32 * MISSILE_TRAIL_LIFE_FACTOR_RANGE;
        let lifetime_ticks = (life_factor * config.duration_seconds * 30.0)
            .round()
            .max(1.0) as u32;
        let delay_ticks = (config.duration_seconds * MISSILE_TRAIL_DELAY_TICKS_PER_SECOND)
            .round()
            .max(0.0) as u32;
        let rotation = (random.next_unit() * std::f64::consts::TAU) as f32;
        let spin_step = (0.5 - random.next_unit() as f32) * MISSILE_TRAIL_SPIN_STEP;
        let base_alpha = (MISSILE_TRAIL_ALPHA_MIN
            + random.next_unit() as f32 * MISSILE_TRAIL_ALPHA_RANGE)
            .clamp(0.0, 1.0);
        let base_size = config.base_size_metres.max(0.0);

        Self {
            timing_state: crate::systems::effects::types::SpriteParticleTimingState {
                emitter_id,
                age_ticks: 0,
                age_fraction: 0.0,
                hold_ticks: delay_ticks,
                fade_ticks: lifetime_ticks,
                life_ticks: delay_ticks.saturating_add(lifetime_ticks).max(1),
                frame: 0,
                size: base_size,
                base_size,
                size_delta: config.growth_per_second(),
                rotation,
                rotation_speed: spin_step * 30.0,
            },
            position,
            velocity: WorldVector::ZERO,
            sprite: config.sprite,
            colour: MISSILE_TRAIL_COLOUR,
            fade_mode: crate::systems::effects::config::SmokeFadeMode::Alpha,
            alpha_state: crate::systems::effects::types::SpriteParticleAlphaState {
                base_alpha,
                alpha: base_alpha,
            },
            min_screen_half_pixels: None,
        }
    }
}

/// Smoke lifetime phase durations converted from authored seconds into ticks.
struct SmokeLifetime {
    /// Ticks the particle remains at full size before fading begins.
    hold_ticks: u32,

    /// Ticks over which the particle fades after its hold phase.
    fade_ticks: u32,

    /// Total particle lifetime ticks clamped to at least one tick.
    life_ticks: u32,
}

/// Computes hold, fade and total lifetime ticks from authored smoke timing.
fn smoke_lifetime(config: &SmokeConfig) -> SmokeLifetime {
    let hold_ticks = (config.smoke_core.life_time.max(0.0) * 30.0)
        .ceil()
        .max(0.0) as u32;
    let fade_ticks = (config.smoke_core.fade_time.max(0.0) * 30.0)
        .ceil()
        .max(0.0) as u32;

    SmokeLifetime {
        hold_ticks,
        fade_ticks,
        life_ticks: (hold_ticks + fade_ticks).max(1),
    }
}

/// Samples one particle rotation speed from the authored range.
fn smoke_rotation_speed(config: &SmokeConfig, random: &mut PseudoRandomState) -> f32 {
    let minimum = config.smoke_min.min_rotation_speed.max(0.0);
    let range =
        (config.smoke_max.max_rotation_speed - config.smoke_min.min_rotation_speed).max(0.0);

    minimum + range * random.next_unit() as f32
}

/// Rotates one cone direction by authored alpha/gamma orientation angles.
fn rotate_cone(direction: WorldVector, alpha: f64, gamma: f64) -> WorldVector {
    let (sa, ca) = alpha.sin_cos();
    let (sg, cg) = gamma.sin_cos();
    let x = direction.x * cg + direction.z * sg;
    let z = -direction.x * sg + direction.z * cg;
    let y = direction.y * ca + x * sa;
    let x = x * ca - direction.y * sa;

    WorldVector::new(x, y, z).normalized()
}

impl SpriteParticle {
    /// Computes one particle's alpha from authored hold/fade timing and intensity.
    pub(super) fn alpha_at(&self, elapsed_ticks: f32) -> f32 {
        let hold = self.timing_state.hold_ticks as f32;

        if elapsed_ticks <= hold {
            return self.alpha_state.base_alpha.clamp(0.0, 1.0);
        }

        let fade = self.timing_state.fade_ticks.max(1) as f32;
        let ratio = ((elapsed_ticks - hold) / fade).clamp(0.0, 1.0);

        (self.alpha_state.base_alpha * (1.0 - ratio)).clamp(0.0, 1.0)
    }
}

/// Advances and expires tracer segments for one tick delta.
pub(super) fn advance_tracers(tracers: &mut Vec<ShotTracer>, tick_delta: f32) {
    for tracer in tracers.iter_mut() {
        advance_effect_clock(&mut tracer.age_ticks, &mut tracer.age_fraction, tick_delta);

        let ratio = (tracer.age_ticks as f32 + tracer.age_fraction) / tracer.life_ticks as f32;

        tracer.alpha = (1.0 - ratio).clamp(0.0, 1.0);
    }

    tracers.retain(|tracer| tracer.age_ticks < tracer.life_ticks);
}

/// Advances and expires hit impact flashes for one tick delta.
pub(super) fn advance_impacts(impacts: &mut Vec<ImpactBurst>, tick_delta: f32) {
    for impact in impacts.iter_mut() {
        advance_effect_clock(
            &mut impact.age.age_ticks,
            &mut impact.age.age_fraction,
            tick_delta,
        );
    }

    impacts.retain(|impact| impact.age.age_ticks < impact.core.duration_ticks);
}

/// Advances and expires material decals for one tick delta.
pub(super) fn advance_decals(decals: &mut Vec<ImpactDecal>, tick_delta: f32) {
    for decal in decals.iter_mut() {
        advance_effect_clock(&mut decal.age_ticks, &mut decal.age_fraction, tick_delta);
    }

    decals.retain(|decal| decal.age_ticks < decal.life_ticks);
}

impl ImpactDecal {
    /// Computes remaining decal alpha.
    pub(super) fn alpha(&self) -> f32 {
        (1.0 - self.age_ticks as f32 / self.life_ticks.max(1) as f32).clamp(0.0, 1.0)
    }
}

/// Advances one fractional 30 Hz tick clock into integer age ticks.
pub(super) fn advance_effect_clock(age_ticks: &mut u32, age_fraction: &mut f32, tick_delta: f32) {
    *age_fraction += tick_delta;

    let whole = age_fraction.floor();

    *age_fraction -= whole;
    *age_ticks += whole as u32;
}

impl SpriteParticle {
    /// Moves one particle through world space for one elapsed delta.
    pub(super) fn advance(&mut self, _age_seconds: f32, delta_seconds: f32) {
        self.position = self
            .position
            .offset_by(self.velocity.scale(f64::from(delta_seconds)));
    }
}
