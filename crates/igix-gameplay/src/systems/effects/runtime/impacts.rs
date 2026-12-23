//! Material and actor impact effect spawning helpers.

use igix_mission::ColorRgb;

use crate::definitions::MaterialImpactEffect;
use crate::player::WorldVector;

use super::super::config::{
    EffectSprite, ExplosionConfig, PARTICLE_MIN_SCREEN_HALF_PIXELS, SmokeFadeMode,
};
use super::super::types::{
    ImpactDecal, SpriteParticle, SpriteParticleAlphaState, SpriteParticleTimingState,
};
use super::EffectRuntime;
use crate::random::PseudoRandomState;

/// Recovered raw-unit conversion for material-impact engine constants.
const RAW_UNITS_TO_METRES: f64 = 1.0 / 4096.0;

/// Recovered dust-burst spawn offset along the hit normal (`163.84 * 3` raw).
const IMPACT_DUST_NORMAL_OFFSET_METRES: f64 = 163.84 * 3.0 * RAW_UNITS_TO_METRES;

/// Recovered second dust-particle vertical offset (`163.84 * 0.25` raw).
const IMPACT_DUST_SECOND_OFFSET_METRES: f64 = 163.84 * 0.25 * RAW_UNITS_TO_METRES;

/// Recovered dust billboard base size (`163.84` raw metres).
const IMPACT_DUST_BASE_SIZE: f32 = (163.84 * RAW_UNITS_TO_METRES) as f32;

/// Recovered dust billboard growth per tick (`0.088888891`) converted to per-second growth.
const IMPACT_DUST_SIZE_DELTA: f32 = 0.088_888_891 * 30.0;

/// Recovered dust velocity factor before raw-per-tick to metres-per-second conversion.
const IMPACT_DUST_RAW_VELOCITY_SCALE: f32 = 4096000.0 * 9.259_259_059_035_685e-6;

/// Conversion from recovered raw units per tick to metres per second.
const IMPACT_DUST_RAW_SPEED_TO_MPS: f32 = (30.0 / 4096.0) as f32;

/// Minimum random dust velocity factor (`0.15`).
const IMPACT_DUST_SPEED_MIN: f64 = 0.15;

/// Random dust velocity factor span (`0.75`).
const IMPACT_DUST_SPEED_RANGE: f64 = 0.75;

/// Minimum random dust lifetime in seconds (`0.75`).
const IMPACT_DUST_LIFE_MIN: f64 = 0.75;

/// Random dust lifetime span in seconds (`0.25`).
const IMPACT_DUST_LIFE_RANGE: f64 = 0.25;

/// Recovered dust rotation increment half-spread.
const IMPACT_DUST_ROTATION_SPREAD: f64 = 0.052_359_879_016_876_22;

/// Recovered dust rotation increment base offset.
const IMPACT_DUST_ROTATION_BASE: f64 = 0.012_799_081_392_586_231;

/// Recovered dust sprite RGB value scaled by the primitive `1 / 128` factor.
const IMPACT_DUST_COLOUR_CHANNEL: f32 = 127.0 / 128.0;

/// Recovered dust particle frame delay before life begins decreasing.
const IMPACT_DUST_DELAY_TICKS: u32 = 15;

/// Recovered dust lifetime decay denominator in ticks.
const IMPACT_DUST_LIFETIME_DECAY_TICKS: f32 = 30.0;

/// Recovered secondary Explosion0 initial radius (`0x45000000` raw = 0.5 m).
const IMPACT_BURST_RADIUS_METRES: f32 = 2048.0 / 4096.0;

/// Recovered secondary Explosion0 falloff parameter (`0x46a00000` raw = 5 m).
const IMPACT_BURST_FALLOFF_METRES: f32 = 20480.0 / 4096.0;

impl EffectRuntime {
    /// Spawns one material-driven decal, dust burst and secondary explosion.
    pub fn spawn_material_impact(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        effect: &MaterialImpactEffect,
    ) {
        if !effect.decal_texture.trim().is_empty() && effect.decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal,
                texture: effect.decal_texture.clone(),
                scale: effect.decal_scale,
            });
        }

        if effect.dust_enabled {
            self.spawn_impact_dust(position, normal);
        }

        if effect.secondary_explosion_enabled {
            self.spawn_secondary_impact_burst(position);
        }
    }

    /// Spawns the recovered concrete dust burst gated by an impact block flag.
    fn spawn_impact_dust(&mut self, position: WorldVector, normal: WorldVector) {
        let mut random = impact_random(self.serial);

        self.serial = self.serial.wrapping_add(1);

        if random.bounded(2) == 0 {
            return;
        }

        let first_position =
            position.offset_by(normal.normalized().scale(IMPACT_DUST_NORMAL_OFFSET_METRES));
        let second_position =
            first_position.offset_by(WorldVector::vertical(IMPACT_DUST_SECOND_OFFSET_METRES));
        let speed = (IMPACT_DUST_SPEED_MIN + IMPACT_DUST_SPEED_RANGE * random.next_unit()) as f32
            * IMPACT_DUST_RAW_VELOCITY_SCALE
            * IMPACT_DUST_RAW_SPEED_TO_MPS;
        let life = (IMPACT_DUST_LIFE_MIN + IMPACT_DUST_LIFE_RANGE * random.next_unit()) as f32;
        let first_rotation = impact_dust_rotation(&mut random);
        let second_rotation = impact_dust_rotation(&mut random);

        self.particles.push(impact_dust_particle(
            first_position,
            speed,
            life,
            first_rotation,
        ));
        self.particles.push(impact_dust_particle(
            second_position,
            speed * 1.25,
            life,
            second_rotation,
        ));
    }

    /// Spawns the recovered secondary Explosion0 burst gated by an impact block flag.
    fn spawn_secondary_impact_burst(&mut self, position: WorldVector) {
        let mut random = impact_random(self.serial);

        self.serial = self.serial.wrapping_add(1);

        let config = ExplosionConfig {
            tuning: crate::flow::types_effects::ExplosionTuning {
                radius: IMPACT_BURST_RADIUS_METRES,
                falloff_radius: IMPACT_BURST_FALLOFF_METRES,
                damage_scale: 0.0,
                sound_name: String::new(),
                fragments: random.bounded(3) + 2,
                fireballs: 0,
            },
        };

        self.spawn_explosion(position, &config);
    }

    /// Spawns the authored material decal for a non-surface target hit.
    ///
    /// Bone/actor hits skip the surface-only dust and secondary Explosion0
    /// paths but may still carry an authored material decal texture.
    pub fn spawn_actor_impact(
        &mut self,
        position: WorldVector,
        material: Option<&MaterialImpactEffect>,
    ) {
        let Some(effect) = material else {
            return;
        };

        if effect.decal_texture.trim().is_empty() || effect.decal_scale <= 0.0 {
            return;
        }

        self.decals.push(ImpactDecal {
            position,
            normal: WorldVector::vertical(1.0),
            texture: effect.decal_texture.clone(),
            scale: effect.decal_scale,
        });
    }
}

/// Seeds one deterministic impact random stream from the effect serial.
fn impact_random(serial: u64) -> PseudoRandomState {
    let seed = (serial as u32).wrapping_mul(0x9e37_79b9).rotate_left(13) ^ 0x5bd1_e995;

    PseudoRandomState::seeded(seed)
}

/// Samples the recovered dust rotation increment as radians per second.
fn impact_dust_rotation(random: &mut PseudoRandomState) -> f32 {
    let value = random.next_unit();

    ((((value - 0.5) + (value - 0.5)) * IMPACT_DUST_ROTATION_SPREAD + IMPACT_DUST_ROTATION_BASE)
        * 30.0) as f32
}

/// Builds one concrete-dust sprite particle from recovered engine parameters.
fn impact_dust_particle(
    position: WorldVector,
    speed: f32,
    life_seconds: f32,
    rotation_speed: f32,
) -> SpriteParticle {
    let fade_ticks = ((life_seconds * IMPACT_DUST_LIFETIME_DECAY_TICKS).ceil() as u32).max(1);
    let life_ticks = IMPACT_DUST_DELAY_TICKS.saturating_add(fade_ticks);
    let alpha = life_seconds.clamp(0.0, 1.0);

    SpriteParticle {
        timing_state: SpriteParticleTimingState {
            emitter_id: -1,
            age_ticks: 0,
            age_fraction: 0.0,
            hold_ticks: IMPACT_DUST_DELAY_TICKS,
            fade_ticks,
            life_ticks,
            frame: 0,
            size: IMPACT_DUST_BASE_SIZE,
            base_size: IMPACT_DUST_BASE_SIZE,
            size_delta: IMPACT_DUST_SIZE_DELTA,
            rotation: 0.0,
            rotation_speed,
        },
        position,
        velocity: WorldVector::vertical(f64::from(speed)),
        sprite: EffectSprite::ConcreteDust,
        colour: ColorRgb {
            red: IMPACT_DUST_COLOUR_CHANNEL,
            green: IMPACT_DUST_COLOUR_CHANNEL,
            blue: IMPACT_DUST_COLOUR_CHANNEL,
        },
        fade_mode: SmokeFadeMode::Alpha,
        alpha_state: SpriteParticleAlphaState {
            base_alpha: alpha,
            alpha,
        },
        min_screen_half_pixels: Some(PARTICLE_MIN_SCREEN_HALF_PIXELS),
    }
}
