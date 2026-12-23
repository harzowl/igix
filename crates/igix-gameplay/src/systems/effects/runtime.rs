//! Deterministic effect runtime consuming authored effect and material data.

use igix_mission::ColorRgb;

use super::config::{
    ENGINE_EXPLOSION_DURATION_TICK_COUNT, ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT,
    ExplosionConfig, M203_RAW_UNITS_PER_METRE, M203_TRAIL_COLOUR_RAW, M203_TRAIL_DELAY_TICKS,
    M203_TRAIL_LIFE_BASE_SECONDS, M203_TRAIL_LIFE_DECAY_TICKS, M203_TRAIL_MIN_SCREEN_HALF_PIXELS,
    M203_TRAIL_PEAK_CHANNEL, M203_TRAIL_ROTATION_BASE, M203_TRAIL_ROTATION_SPREAD,
    M203_TRAIL_SPRITE, M203_TRAIL_VELOCITY_BASE_RAW, M203_TRAIL_VELOCITY_RANGE_RAW,
    MissileTrailConfig, RECOVERED_MISSILE_TRAIL_CAPACITY, SmokeConfig,
};
use super::runtime_helpers::{
    advance_decals, advance_effect_clock, advance_impacts, advance_tracers,
};
use super::types::{
    EffectDescriptor, ExplosionBurst, ExplosionBurstTiming, ImpactBurst, ImpactDecal, ShotTracer,
    SpriteParticle,
};
use crate::player::WorldVector;
use crate::random::PseudoRandomState;

mod impacts;

/// Deterministic particle and transient effect runtime.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectRuntime {
    /// Active sprite particles.
    pub particles: Vec<SpriteParticle>,

    /// Active explosion bursts.
    pub explosions: Vec<ExplosionBurst>,

    /// Active shot tracer segments.
    pub tracers: Vec<ShotTracer>,

    /// Active hit-point impact flashes.
    pub impacts: Vec<ImpactBurst>,

    /// Active material decals.
    pub decals: Vec<ImpactDecal>,

    /// Monotonic serial used for deterministic effect randomness.
    pub serial: u64,
}

/// Loaded fields needed to append one explosion burst record.
struct ExplosionBurstSpec<'a> {
    /// Burst origin in metres.
    position: WorldVector,

    /// Burst radius in metres.
    radius: f32,

    /// Falloff radius in metres.
    falloff_radius: f32,

    /// Explosion damage scale.
    damage_scale: f32,

    /// Horizontal effect scale in metres.
    horizontal_scale: f32,

    /// Vertical effect scale in metres.
    vertical_scale: f32,

    /// Fragment spawn budget.
    fragments: u32,

    /// Fireball spawn budget.
    fireballs: u32,

    /// Authored explosion sound name.
    sound_name: &'a str,
}

impl EffectRuntime {
    /// Creates an empty effect runtime.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Emits smoke particles for one authored emitter step.
    ///
    /// Existing particles owned by `emitter_id` are translated by `movement`
    /// when the emitter's `Move Particles` flag is enabled. New particles are
    /// capped by the authored emitter particle capacity and seeded
    /// deterministically from the emitter id, mission tick and serial.
    pub fn emit_smoke(
        &mut self,
        emitter_id: i32,
        position: WorldVector,
        movement: WorldVector,
        config: &SmokeConfig,
        emitted: u32,
        tick: u64,
    ) {
        if config.smoke_core.move_particles
            && (movement.x != 0.0 || movement.y != 0.0 || movement.z != 0.0)
        {
            for particle in &mut self.particles {
                if particle.timing_state.emitter_id == emitter_id {
                    particle.position = particle.position.offset_by(movement);
                }
            }
        }

        let active = self
            .particles
            .iter()
            .filter(|particle| particle.timing_state.emitter_id == emitter_id)
            .count();
        let available = config.smoke_particle.particle_count.saturating_sub(active);
        let count = usize::try_from(emitted)
            .unwrap_or(usize::MAX)
            .min(available);

        let prefix = ((tick as u32).rotate_left(13)) ^ ((emitter_id as u32).rotate_left(7));

        for index in 0..count {
            let mut random = self.particle_random(prefix, index as u32);

            self.particles.push(SpriteParticle::spawn_smoke(
                emitter_id,
                position,
                config,
                &mut random,
            ));
        }
    }

    /// Spawns one explosion burst from authored explosion configuration.
    pub fn spawn_explosion(&mut self, position: WorldVector, config: &ExplosionConfig) {
        let radius = config.tuning.radius.max(0.0);

        self.spawn_explosion_spec(ExplosionBurstSpec {
            position,
            radius,
            falloff_radius: config.tuning.falloff_radius.max(0.0),
            damage_scale: config.tuning.damage_scale.max(0.0),
            horizontal_scale: radius,
            vertical_scale: radius,
            fragments: config.tuning.fragments,
            fireballs: config.tuning.fireballs,
            sound_name: &config.tuning.sound_name,
        });
    }

    /// Spawns one burst with independent horizontal and vertical effect scales.
    pub fn spawn_magic_explosion(
        &mut self,
        position: WorldVector,
        horizontal_scale: f32,
        vertical_scale: f32,
        fragments: u32,
        fireballs: u32,
        sound_name: &str,
    ) {
        self.spawn_explosion_spec(ExplosionBurstSpec {
            position,
            radius: horizontal_scale.max(vertical_scale).max(0.0),
            falloff_radius: 0.0,
            damage_scale: 0.0,
            horizontal_scale,
            vertical_scale,
            fragments,
            fireballs,
            sound_name,
        });
    }

    /// Appends one burst record with explicit scale and budget fields.
    fn spawn_explosion_spec(&mut self, spec: ExplosionBurstSpec<'_>) {
        self.explosions.push(ExplosionBurst {
            position: spec.position,
            radius: spec.radius,
            falloff_radius: spec.falloff_radius,
            damage_scale: spec.damage_scale,
            horizontal_scale: spec.horizontal_scale.max(0.0),
            vertical_scale: spec.vertical_scale.max(0.0),
            timing: ExplosionBurstTiming {
                age_ticks: 0,
                age_fraction: 0.0,
                duration_ticks: ENGINE_EXPLOSION_DURATION_TICK_COUNT.max(1),
            },
            fragments_left: spec.fragments,
            fireballs: spec.fireballs,
            fireballs_left: spec.fireballs,
            sound_name: spec.sound_name.trim().to_owned(),
        });
    }

    /// Spawns one tracer segment using authored start/end colours.
    pub fn spawn_tracer(
        &mut self,
        start: WorldVector,
        end: WorldVector,
        life_ticks: u32,
        start_colour: ColorRgb,
        end_colour: ColorRgb,
    ) {
        self.tracers.push(ShotTracer {
            start,
            end,
            start_colour,
            end_colour,
            age_ticks: 0,
            age_fraction: 0.0,
            life_ticks: life_ticks.max(1),
            alpha: 1.0,
        });
    }

    /// Spawns loaded missile-trail smoke samples along one flight update.
    pub fn spawn_missile_trail(
        &mut self,
        position: WorldVector,
        config: &MissileTrailConfig,
        samples: u32,
    ) {
        let requested = samples as usize;
        let available = RECOVERED_MISSILE_TRAIL_CAPACITY.saturating_sub(self.particles.len());
        let count = requested.min(available);

        for index in 0..count {
            let mut random = self.particle_random(0, index as u32);

            self.particles.push(SpriteParticle::spawn_missile_trail(
                -1,
                position,
                config,
                &mut random,
            ));
        }
    }

    /// Spawns one recovered M203 projectile trail particle for one update tick.
    pub fn spawn_m203_trail(&mut self, position: WorldVector) {
        let mut random = self.particle_random(0x4d32_3033, 0);
        let velocity_raw =
            M203_TRAIL_VELOCITY_BASE_RAW + random.next_unit() * M203_TRAIL_VELOCITY_RANGE_RAW;
        let life_seconds = M203_TRAIL_LIFE_BASE_SECONDS * (1.0 + random.next_unit() as f32);
        let rotation_roll = random.next_unit();
        let rotation_step = ((rotation_roll - 0.5) + (rotation_roll - 0.5))
            * M203_TRAIL_ROTATION_SPREAD
            + M203_TRAIL_ROTATION_BASE;
        let decay_ticks = life_seconds * M203_TRAIL_LIFE_DECAY_TICKS;
        let life_after_delay = decay_ticks.ceil().max(1.0) as u32;
        let full_alpha_ticks = ((life_seconds - 1.0 / M203_TRAIL_PEAK_CHANNEL).max(0.0)
            * M203_TRAIL_LIFE_DECAY_TICKS)
            .floor() as u32;
        let full_alpha_ticks = full_alpha_ticks.min(life_after_delay);
        let fade_ticks = life_after_delay.saturating_sub(full_alpha_ticks).max(1);
        let hold_ticks = M203_TRAIL_DELAY_TICKS + full_alpha_ticks;
        let colour_channel = (M203_TRAIL_COLOUR_RAW / 128.0).clamp(0.0, 1.0);

        self.particles.push(SpriteParticle {
            timing_state: crate::systems::effects::types::SpriteParticleTimingState {
                emitter_id: -2,
                age_ticks: 0,
                age_fraction: 0.0,
                hold_ticks,
                fade_ticks,
                life_ticks: hold_ticks + fade_ticks,
                frame: 0,
                size: 0.0,
                base_size: 0.0,
                size_delta: 0.0,
                rotation: 0.0,
                rotation_speed: (rotation_step * 30.0) as f32,
            },
            position,
            velocity: WorldVector::horizontal(velocity_raw * 30.0 / M203_RAW_UNITS_PER_METRE, 0.0),
            sprite: M203_TRAIL_SPRITE,
            colour: ColorRgb {
                red: colour_channel,
                green: colour_channel,
                blue: colour_channel,
            },
            fade_mode: super::config::SmokeFadeMode::Additive,
            alpha_state: crate::systems::effects::types::SpriteParticleAlphaState {
                base_alpha: 1.0,
                alpha: 1.0,
            },
            min_screen_half_pixels: Some(M203_TRAIL_MIN_SCREEN_HALF_PIXELS),
        });
    }

    /// Builds one deterministic particle generator and advances the serial.
    fn particle_random(&mut self, prefix: u32, index: u32) -> PseudoRandomState {
        let seed = prefix ^ ((self.serial as u32).wrapping_mul(0x9e37_79b9)) ^ index;
        let random = PseudoRandomState::seeded(seed);

        self.serial = self.serial.wrapping_add(1);

        random
    }

    /// Advances all particles and bursts one tick and removes expired ones.
    pub fn step(&mut self) {
        self.advance(1.0 / 30.0);
    }

    /// Advances particles and bursts by a real elapsed time delta in seconds.
    pub fn advance(&mut self, delta_seconds: f64) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let dt = delta_seconds as f32;
        let tick_delta = dt * 30.0;

        for particle in &mut self.particles {
            advance_effect_clock(
                &mut particle.timing_state.age_ticks,
                &mut particle.timing_state.age_fraction,
                tick_delta,
            );

            let age_seconds = (particle.timing_state.age_ticks as f32
                + particle.timing_state.age_fraction)
                / 30.0;
            let elapsed_ticks =
                particle.timing_state.age_ticks as f32 + particle.timing_state.age_fraction;

            particle.advance(age_seconds, dt);
            particle.timing_state.size = particle.timing_state.base_size
                * (1.0 + particle.timing_state.size_delta * age_seconds).max(0.0);
            particle.timing_state.rotation += particle.timing_state.rotation_speed * dt;
            particle.alpha_state.alpha = particle.alpha_at(elapsed_ticks);
        }

        self.retain_particles();

        for explosion in &mut self.explosions {
            explosion.timing.age_fraction += tick_delta;

            let whole = explosion.timing.age_fraction.floor();

            explosion.timing.age_fraction -= whole;

            for _ in 0..whole as u32 {
                explosion.timing.age_ticks += 1;

                if explosion.fragments_left > 0
                    && explosion.timing.age_ticks % ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT
                        == 0
                {
                    explosion.fragments_left -= 1;
                }

                if explosion.fireballs_left > 0
                    && explosion.timing.age_ticks % ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT
                        == 0
                {
                    explosion.fireballs_left -= 1;
                }
            }
        }

        self.explosions
            .retain(|explosion| explosion.timing.age_ticks < explosion.timing.duration_ticks);

        advance_tracers(&mut self.tracers, tick_delta);
        advance_impacts(&mut self.impacts, tick_delta);
        advance_decals(&mut self.decals, tick_delta);
    }

    /// Removes particles whose integer lifetime has elapsed.
    fn retain_particles(&mut self) {
        self.particles
            .retain(|particle| particle.timing_state.age_ticks < particle.timing_state.life_ticks);
    }

    /// Builds renderer-facing descriptors for active effects.
    #[must_use]
    pub fn descriptors(&self) -> Vec<EffectDescriptor> {
        let mut output = Vec::new();

        for particle in &self.particles {
            output.push(EffectDescriptor::Sprite {
                position: particle.position,
                sprite: particle.sprite,
                frame: particle.timing_state.frame,
                size: crate::systems::effects::types::SpriteSizeState {
                    current: particle.timing_state.size,
                    base: particle.timing_state.base_size,
                    delta: particle.timing_state.size_delta,
                },
                age_ticks: particle.timing_state.age_ticks,
                life_ticks: particle.timing_state.life_ticks,
                rotation: particle.timing_state.rotation,
                alpha: particle.alpha_state.alpha,
                colour: particle.colour,
                fade_mode: particle.fade_mode,
                min_screen_half_pixels: particle.min_screen_half_pixels,
            });
        }

        for explosion in &self.explosions {
            output.push(EffectDescriptor::Explosion {
                position: explosion.position,
                expansion: explosion.timing.age_ticks as f32
                    / explosion.timing.duration_ticks as f32,
                radius: explosion.radius,
                falloff_radius: explosion.falloff_radius,
                horizontal_scale: explosion.horizontal_scale,
                vertical_scale: explosion.vertical_scale,
                damage_scale: explosion.damage_scale,
                fireballs: explosion.fireballs,
                fireballs_left: explosion.fireballs_left,
            });
        }

        for tracer in &self.tracers {
            output.push(EffectDescriptor::Tracer {
                start: tracer.start,
                end: tracer.end,
                start_colour: tracer.start_colour,
                end_colour: tracer.end_colour,
                alpha: tracer.alpha,
            });
        }

        for impact in &self.impacts {
            output.push(EffectDescriptor::Impact {
                position: impact.position,
                normal: impact.normal,
                lethal: impact.core.lethal,
                effect_resource: impact.core.effect_resource.clone(),
                expansion: impact.age.age_ticks as f32 / impact.core.duration_ticks as f32,
                radius: impact.core.radius,
                material_index: impact.material.material_index,
                material_name: impact.material.material_name.clone(),
                colour: impact.colour,
                decal_texture: impact.decal.decal_texture.clone(),
                decal_scale: impact.decal.decal_scale,
            });
        }

        for decal in &self.decals {
            output.push(EffectDescriptor::Decal {
                position: decal.position,
                normal: decal.normal,
                texture: decal.texture.clone(),
                scale: decal.scale,
                alpha: decal.alpha(),
            });
        }

        output
    }
}
