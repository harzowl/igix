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

/// One short-lived fired-shot tracer segment.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotTracer {
    /// World-space ray start.
    pub start: WorldVector,

    /// World-space ray end or impact point.
    pub end: WorldVector,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total tracer lifetime ticks.
    pub life_ticks: u32,

    /// Blended alpha in 0..=1 derived from remaining lifetime fraction.
    pub alpha: f32,
}

/// One short-lived impact flash at a hit point.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurst {
    /// Impact world position.
    pub position: WorldVector,

    /// Whether the hit killed its target.
    pub lethal: bool,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total impact lifetime ticks.
    pub duration_ticks: u32,

    /// Maximum impact flash radius in metres.
    pub radius: f32,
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

    /// Fired-shot tracer line descriptor.
    Tracer {
        /// Ray start position.
        start: WorldVector,

        /// Ray end or impact position.
        end: WorldVector,

        /// Remaining alpha in 0..=1.
        alpha: f32,
    },

    /// Hit-point flash descriptor.
    Impact {
        /// Impact world position.
        position: WorldVector,

        /// Whether the hit was lethal.
        lethal: bool,

        /// Current normalized expansion in 0..=1.
        expansion: f32,

        /// Maximum flash radius in metres.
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

    /// Active shot tracer segments.
    pub tracers: Vec<ShotTracer>,

    /// Active hit-point impact flashes.
    pub impacts: Vec<ImpactBurst>,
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

    /// Spawns one short-lived tracer segment between two world points.
    pub fn spawn_tracer(&mut self, start: WorldVector, end: WorldVector, life_ticks: u32) {
        self.tracers.push(ShotTracer {
            start,
            end,
            age_ticks: 0,
            age_fraction: 0.0,
            life_ticks: life_ticks.max(1),
            alpha: 1.0,
        });
    }

    /// Spawns one short-lived impact flash at a hit point.
    pub fn spawn_impact(&mut self, position: WorldVector, lethal: bool) {
        self.impacts.push(ImpactBurst {
            position,
            lethal,
            age_ticks: 0,
            age_fraction: 0.0,
            duration_ticks: 8,
            radius: 0.35,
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

        advance_tracers(&mut self.tracers, 1.0);
        advance_impacts(&mut self.impacts, 1.0);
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

        advance_tracers(&mut self.tracers, tick_delta);
        advance_impacts(&mut self.impacts, tick_delta);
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

        for tracer in &self.tracers {
            output.push(EffectDescriptor::Tracer {
                start: tracer.start,
                end: tracer.end,
                alpha: tracer.alpha,
            });
        }

        for impact in &self.impacts {
            output.push(EffectDescriptor::Impact {
                position: impact.position,
                lethal: impact.lethal,
                expansion: impact.age_ticks as f32 / impact.duration_ticks as f32,
                radius: impact.radius,
            });
        }

        output
    }
}

/// Advances and expires tracer segments for one tick delta.
fn advance_tracers(tracers: &mut Vec<ShotTracer>, tick_delta: f32) {
    for tracer in tracers.iter_mut() {
        advance_effect_clock(&mut tracer.age_ticks, &mut tracer.age_fraction, tick_delta);

        let ratio = (tracer.age_ticks as f32 + tracer.age_fraction) / tracer.life_ticks as f32;

        tracer.alpha = (1.0 - ratio).clamp(0.0, 1.0);
    }

    tracers.retain(|tracer| tracer.age_ticks < tracer.life_ticks);
}

/// Advances and expires hit impact flashes for one tick delta.
fn advance_impacts(impacts: &mut Vec<ImpactBurst>, tick_delta: f32) {
    for impact in impacts.iter_mut() {
        advance_effect_clock(&mut impact.age_ticks, &mut impact.age_fraction, tick_delta);
    }

    impacts.retain(|impact| impact.age_ticks < impact.duration_ticks);
}

/// Advances one fractional 30 Hz tick clock into integer age ticks.
fn advance_effect_clock(age_ticks: &mut u32, age_fraction: &mut f32, tick_delta: f32) {
    *age_fraction += tick_delta;

    let whole = age_fraction.floor();

    *age_fraction -= whole;
    *age_ticks += whole as u32;
}

/// Moves one particle and updates alpha from its lifetime ratio.
fn move_particle(particle: &mut SpriteParticle, ratio: f32, delta_seconds: f32) {
    particle.position = particle
        .position
        .offset_by(particle.velocity.scale(f64::from(delta_seconds)));
    particle.alpha = (1.0 - ratio).clamp(0.0, 1.0);
}
