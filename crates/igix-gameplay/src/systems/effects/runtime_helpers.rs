//! Particle, tracer, impact and decal stepping helpers for the effect runtime.

use super::config::{
    MISSILE_TRAIL_ALPHA_MIN, MISSILE_TRAIL_ALPHA_RANGE, MISSILE_TRAIL_COLOUR,
    MISSILE_TRAIL_DELAY_TICKS_PER_SECOND, MISSILE_TRAIL_LIFE_FACTOR_MIN,
    MISSILE_TRAIL_LIFE_FACTOR_RANGE, MISSILE_TRAIL_SPIN_STEP, MissileTrailConfig,
    PARTICLE_MIN_SCREEN_HALF_PIXELS, SmokeConfig,
};
use super::types::{ShotTracer, SpriteParticle};
use crate::player::WorldVector;
use crate::random::PseudoRandomState;
use igix_mission::ColorRgb;

/// Primitive colour scale recovered from `SetPrimitiveVertex` (`1 / 128`)
/// combined with `SmokeScriptWriteHandler`'s `63.0` colour multiplier.
const SMOKE_COLOUR_SCALE: f32 = 63.0 / 128.0;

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
        let spawn_radius = radius * random.next_unit();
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
            ((random.next_unit() - 0.5) as f32 * config.smoke_max.max_random_angle.max(0.0)) as f64;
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
            colour: ColorRgb {
                red: (config.colour.red * SMOKE_COLOUR_SCALE).clamp(0.0, 1.0),
                green: (config.colour.green * SMOKE_COLOUR_SCALE).clamp(0.0, 1.0),
                blue: (config.colour.blue * SMOKE_COLOUR_SCALE).clamp(0.0, 1.0),
            },
            fade_mode: config.fade_mode,
            alpha_state: crate::systems::effects::types::SpriteParticleAlphaState {
                base_alpha: config.smoke_core.intensity.clamp(0.0, 1.0),
                alpha: config.smoke_core.intensity.clamp(0.0, 1.0),
            },
            min_screen_half_pixels: Some(PARTICLE_MIN_SCREEN_HALF_PIXELS),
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
            min_screen_half_pixels: Some(PARTICLE_MIN_SCREEN_HALF_PIXELS),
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

/// Rotates one render-local cone direction by authored raw alpha/gamma angles.
///
/// Recovered smoke setup builds the raw `Rz(gamma) * Rx(alpha)` basis with the
/// raw `+Z` axis, then spawns the cone around that direction. Conjugating the
/// rotation into render Y-up axes applies raw X pitch first and raw Z yaw
/// second, so the authored angles steer the plume heading as well as pitch.
fn rotate_cone(direction: WorldVector, alpha: f64, gamma: f64) -> WorldVector {
    let (sa, ca) = alpha.sin_cos();
    let (sg, cg) = gamma.sin_cos();
    let pitched_y = direction.y * ca - direction.z * sa;
    let pitched_z = direction.y * sa + direction.z * ca;
    let x = direction.x * cg + pitched_z * sg;
    let z = -direction.x * sg + pitched_z * cg;

    WorldVector::new(x, pitched_y, z).normalized()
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

/// Advances and expires one-frame tracer segments for one tick delta.
///
/// A recovered gun-shot segment is drawn by the post-update pass of the frame
/// that allocates it and removed before the following post-update. The
/// runtime advances effects at the end of the spawn frame, so the segment
/// remains visible through the first elapsed tick and expires once elapsed
/// time passes its one-tick lifetime.
pub(super) fn advance_tracers(tracers: &mut Vec<ShotTracer>, tick_delta: f32) {
    for tracer in tracers.iter_mut() {
        advance_effect_clock(&mut tracer.age_ticks, &mut tracer.age_fraction, tick_delta);
        tracer.alpha = 1.0;
    }

    tracers
        .retain(|tracer| tracer.age_ticks as f32 + tracer.age_fraction <= tracer.life_ticks as f32);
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
