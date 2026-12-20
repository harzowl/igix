//! Data-driven sprite particle, explosion and weather effect simulation.

use crate::player::WorldVector;

/// One billboard sprite particle record.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteParticle {
    /// World position in metres.
    pub position: WorldVector,

    /// Velocity in metres per second.
    pub velocity: WorldVector,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total lifetime ticks.
    pub life_ticks: u32,

    /// Sprite frame index.
    pub frame: usize,

    /// World size in metres.
    pub size: f32,

    /// Blended alpha in 0..=1 derived from remaining lifetime fraction.
    pub alpha: f32,
}

/// One explosion fireball/fragment burst state.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionBurst {
    /// Burst origin in metres.
    pub position: WorldVector,

    /// Burst radius in metres.
    pub radius: f32,

    /// Elapsed ticks since detonation.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total burst duration ticks.
    pub duration_ticks: u32,

    /// Remaining fragment spawn budget.
    pub fragments_left: u32,
}

/// Renderer-facing effect draw descriptor.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectDescriptor {
    /// Billboard sprite particle descriptor.
    Sprite {
        /// Particle world position.
        position: WorldVector,

        /// Sprite frame index.
        frame: usize,

        /// World size in metres.
        size: f32,

        /// Blended alpha in 0..=1.
        alpha: f32,
    },

    /// Expanding textured fireball descriptor.
    Explosion {
        /// Burst world position.
        position: WorldVector,

        /// Current normalized expansion in 0..=1.
        expansion: f32,

        /// Source radius in metres.
        radius: f32,
    },
}

/// Deterministic particle and transient effect runtime.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectRuntime {
    /// Active sprite particles.
    pub particles: Vec<SpriteParticle>,

    /// Active explosion bursts.
    pub explosions: Vec<ExplosionBurst>,
}

impl EffectRuntime {
    /// Creates an empty effect runtime.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns data-driven smoke particles around a position.
    pub fn spawn_smoke(&mut self, position: WorldVector, count: usize, life_ticks: u32) {
        for index in 0..count {
            let offset = (index as f64 - count as f64 * 0.5) * 0.05;

            self.particles.push(SpriteParticle {
                position: position.offset_by(WorldVector::new(offset, 0.0, 0.0)),
                velocity: WorldVector::new(0.0, 0.22 + index as f64 * 0.01, 0.0),
                age_ticks: 0,
                age_fraction: 0.0,
                life_ticks: life_ticks.max(1),
                frame: index,
                size: 0.5,
                alpha: 1.0,
            });
        }
    }

    /// Spawns one explosion burst with fragments.
    pub fn spawn_explosion(
        &mut self,
        position: WorldVector,
        radius: f32,
        duration_ticks: u32,
        fragments: u32,
    ) {
        self.explosions.push(ExplosionBurst {
            position,
            radius,
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: duration_ticks.max(1),
            fragments_left: fragments,
        });
    }

    /// Advances all particles and bursts one tick and removes expired ones.
    pub fn step(&mut self) {
        let dt = 1.0 / 30.0;

        for particle in &mut self.particles {
            let ratio = particle.age_ticks as f32 / particle.life_ticks as f32;

            particle.age_ticks += 1;
            move_particle(particle, ratio, dt);
        }

        self.retain_particles();

        for explosion in &mut self.explosions {
            explosion.age_ticks += 1;

            if explosion.age_ticks % 3 == 0 && explosion.fragments_left > 0 {
                explosion.fragments_left -= 1;
            }
        }

        self.explosions
            .retain(|explosion| explosion.age_ticks < explosion.duration_ticks);
    }

    /// Advances particles and bursts by a real elapsed time delta in seconds.
    pub fn advance(&mut self, delta_seconds: f64) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        let dt = delta_seconds as f32;
        let tick_delta = dt * 30.0;

        for particle in &mut self.particles {
            particle.age_fraction += tick_delta;

            let whole = particle.age_fraction.floor();

            particle.age_fraction -= whole;
            particle.age_ticks += whole as u32;

            let ratio =
                (particle.age_ticks as f32 + particle.age_fraction) / particle.life_ticks as f32;

            move_particle(particle, ratio, dt);
        }

        self.retain_particles();

        for explosion in &mut self.explosions {
            explosion.age_fraction += tick_delta;

            let whole = explosion.age_fraction.floor();

            explosion.age_fraction -= whole;

            for _ in 0..whole as u32 {
                explosion.age_ticks += 1;

                if explosion.age_ticks % 3 == 0 && explosion.fragments_left > 0 {
                    explosion.fragments_left -= 1;
                }
            }
        }

        self.explosions
            .retain(|explosion| explosion.age_ticks < explosion.duration_ticks);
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
                frame: particle.frame,
                size: particle.size,
                alpha: particle.alpha,
            });
        }

        for explosion in &self.explosions {
            output.push(EffectDescriptor::Explosion {
                position: explosion.position,
                expansion: explosion.age_ticks as f32 / explosion.duration_ticks as f32,
                radius: explosion.radius,
            });
        }

        output
    }
}

/// Moves one particle and updates alpha from its lifetime ratio.
fn move_particle(particle: &mut SpriteParticle, ratio: f32, delta_seconds: f32) {
    particle.position = particle
        .position
        .offset_by(particle.velocity.scale(f64::from(delta_seconds)));
    particle.alpha = (1.0 - ratio).clamp(0.0, 1.0);
}
