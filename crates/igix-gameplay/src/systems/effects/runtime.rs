//! Deterministic effect runtime consuming authored effect and material data.

use igix_mission::ColorRgb;

use super::config::{
    ENGINE_DECAL_LIFETIME_TICK_COUNT, ENGINE_EXPLOSION_DURATION_TICK_COUNT,
    ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT, ENGINE_IMPACT_FLASH_RADIUS,
    ENGINE_IMPACT_FLASH_TICK_COUNT, EffectSprite, ExplosionConfig, SmokeConfig,
};
use super::runtime_helpers::{
    advance_decals, advance_effect_clock, advance_impacts, advance_tracers, decal_alpha,
    move_particle, particle_alpha, spawn_smoke_particle,
};
use super::types::{
    EffectDescriptor, ExplosionBurst, ImpactBurst, ImpactDecal, ShotTracer, SpriteParticle,
};
use crate::definitions::MaterialImpactEffect;
use crate::player::WorldVector;
use crate::random::PseudoRandomState;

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
        if config.move_particles && (movement.x != 0.0 || movement.y != 0.0 || movement.z != 0.0) {
            for particle in &mut self.particles {
                if particle.emitter_id == emitter_id {
                    particle.position = particle.position.offset_by(movement);
                }
            }
        }

        let active = self
            .particles
            .iter()
            .filter(|particle| particle.emitter_id == emitter_id)
            .count();
        let available = config.particle_count.saturating_sub(active);
        let count = usize::try_from(emitted)
            .unwrap_or(usize::MAX)
            .min(available);

        for index in 0..count {
            let seed = ((tick as u32).rotate_left(13))
                ^ ((emitter_id as u32).rotate_left(7))
                ^ ((self.serial as u32).wrapping_mul(0x9e37_79b9))
                ^ index as u32;
            let mut random = PseudoRandomState::seeded(seed);

            self.serial = self.serial.wrapping_add(1);
            self.particles.push(spawn_smoke_particle(
                emitter_id,
                position,
                config,
                &mut random,
            ));
        }
    }

    /// Spawns one explosion burst from authored explosion configuration.
    pub fn spawn_explosion(&mut self, position: WorldVector, config: &ExplosionConfig) {
        self.explosions.push(ExplosionBurst {
            position,
            radius: config.radius.max(0.0),
            falloff_radius: config.falloff_radius.max(0.0),
            damage_scale: config.damage_scale.max(0.0),
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: ENGINE_EXPLOSION_DURATION_TICK_COUNT.max(1),
            fragments_left: config.fragments,
            fireballs: config.fireballs,
            fireballs_left: config.fireballs,
            sound_name: config.sound_name.trim().to_owned(),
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

    /// Spawns one material-driven impact flash, decal and optional sound event.
    pub fn spawn_material_impact(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        effect: &MaterialImpactEffect,
        lethal: bool,
    ) {
        let radius = if effect.decal_scale > 0.0 {
            effect.decal_scale.max(ENGINE_IMPACT_FLASH_RADIUS)
        } else {
            ENGINE_IMPACT_FLASH_RADIUS
        };

        self.impacts.push(ImpactBurst {
            position,
            normal,
            lethal,
            material_index: Some(effect.material_index),
            material_name: Some(effect.material_name.clone()),
            colour: effect.colour,
            decal_texture: effect.decal_texture.clone(),
            secondary_texture: effect.secondary_texture.clone(),
            decal_scale: effect.decal_scale,
            effect_resource: effect.effect_resource.clone(),
            sound_name: effect.impact_sound.clone(),
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: ENGINE_IMPACT_FLASH_TICK_COUNT,
            radius,
        });

        if !effect.decal_texture.trim().is_empty() && effect.decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal,
                texture: effect.decal_texture.clone(),
                scale: effect.decal_scale,
                age_ticks: 0,
                age_fraction: 0.0,
                life_ticks: ENGINE_DECAL_LIFETIME_TICK_COUNT,
            });
        }
    }

    /// Spawns one fallback impact flash for a non-material target such as an actor.
    pub fn spawn_actor_impact(
        &mut self,
        position: WorldVector,
        lethal: bool,
        material: Option<&MaterialImpactEffect>,
    ) {
        let (
            colour,
            decal_texture,
            decal_scale,
            effect_resource,
            sound_name,
            material_index,
            material_name,
        ) = match material {
            Some(effect) => (
                effect.colour,
                effect.decal_texture.clone(),
                effect.decal_scale,
                effect.effect_resource.clone(),
                effect.impact_sound.clone(),
                Some(effect.material_index),
                Some(effect.material_name.clone()),
            ),
            None => (
                ColorRgb {
                    red: 1.0,
                    green: 1.0,
                    blue: 1.0,
                },
                String::new(),
                0.0,
                String::new(),
                None,
                None,
                None,
            ),
        };

        self.impacts.push(ImpactBurst {
            position,
            normal: WorldVector::vertical(1.0),
            lethal,
            material_index,
            material_name,
            colour,
            decal_texture: decal_texture.clone(),
            secondary_texture: String::new(),
            decal_scale,
            effect_resource,
            sound_name,
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: ENGINE_IMPACT_FLASH_TICK_COUNT,
            radius: ENGINE_IMPACT_FLASH_RADIUS.max(decal_scale),
        });

        if !decal_texture.trim().is_empty() && decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal: WorldVector::vertical(1.0),
                texture: decal_texture,
                scale: decal_scale,
                age_ticks: 0,
                age_fraction: 0.0,
                life_ticks: ENGINE_DECAL_LIFETIME_TICK_COUNT,
            });
        }
    }

    /// Spawns a short engine-fallback trail puff using an authored sprite.
    pub fn spawn_trail_puff(&mut self, position: WorldVector, sprite: EffectSprite) {
        let config = SmokeConfig::engine_trail(Some(sprite));

        self.emit_smoke(-1, position, WorldVector::ZERO, &config, 1, self.serial);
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
                &mut particle.age_ticks,
                &mut particle.age_fraction,
                tick_delta,
            );

            let age_seconds = (particle.age_ticks as f32 + particle.age_fraction) / 30.0;
            let elapsed_ticks = particle.age_ticks as f32 + particle.age_fraction;

            move_particle(particle, age_seconds, dt);
            particle.size = particle.base_size * (1.0 + particle.size_delta * age_seconds).max(0.0);
            particle.rotation += particle.rotation_speed * dt;
            particle.alpha = particle_alpha(particle, elapsed_ticks);
        }

        self.retain_particles();

        for explosion in &mut self.explosions {
            explosion.age_fraction += tick_delta;

            let whole = explosion.age_fraction.floor();

            explosion.age_fraction -= whole;

            for _ in 0..whole as u32 {
                explosion.age_ticks += 1;

                if explosion.fragments_left > 0
                    && explosion.age_ticks % ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT == 0
                {
                    explosion.fragments_left -= 1;
                }

                if explosion.fireballs_left > 0
                    && explosion.age_ticks % ENGINE_EXPLOSION_FRAGMENT_INTERVAL_TICK_COUNT == 0
                {
                    explosion.fireballs_left -= 1;
                }
            }
        }

        self.explosions
            .retain(|explosion| explosion.age_ticks < explosion.duration_ticks);

        advance_tracers(&mut self.tracers, tick_delta);
        advance_impacts(&mut self.impacts, tick_delta);
        advance_decals(&mut self.decals, tick_delta);
    }

    /// Removes particles whose integer lifetime has elapsed.
    fn retain_particles(&mut self) {
        self.particles
            .retain(|particle| particle.age_ticks < particle.life_ticks);
    }

    /// Builds renderer-facing descriptors for active effects.
    #[must_use]
    pub fn descriptors(&self) -> Vec<EffectDescriptor> {
        let mut output = Vec::new();

        for particle in &self.particles {
            output.push(EffectDescriptor::Sprite {
                position: particle.position,
                sprite: particle.sprite,
                frame: particle.frame,
                size: particle.size,
                base_size: particle.base_size,
                size_delta: particle.size_delta,
                age_ticks: particle.age_ticks,
                life_ticks: particle.life_ticks,
                rotation: particle.rotation,
                colour: particle.colour,
                fade_mode: particle.fade_mode,
                alpha: particle.alpha,
            });
        }

        for explosion in &self.explosions {
            output.push(EffectDescriptor::Explosion {
                position: explosion.position,
                expansion: explosion.age_ticks as f32 / explosion.duration_ticks as f32,
                radius: explosion.radius,
                falloff_radius: explosion.falloff_radius,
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
                lethal: impact.lethal,
                material_index: impact.material_index,
                material_name: impact.material_name.clone(),
                colour: impact.colour,
                decal_texture: impact.decal_texture.clone(),
                decal_scale: impact.decal_scale,
                effect_resource: impact.effect_resource.clone(),
                expansion: impact.age_ticks as f32 / impact.duration_ticks as f32,
                radius: impact.radius,
            });
        }

        for decal in &self.decals {
            output.push(EffectDescriptor::Decal {
                position: decal.position,
                normal: decal.normal,
                texture: decal.texture.clone(),
                scale: decal.scale,
                alpha: decal_alpha(decal),
            });
        }

        output
    }
}
