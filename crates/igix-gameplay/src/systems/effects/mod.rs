//! Data-driven sprite particle, explosion, tracer, impact, decal and weather effects.

pub mod config;
pub(crate) mod runtime;
pub(crate) mod runtime_helpers;
pub mod types;

pub use config::{
    EFFECT_SPRITES, EffectSprite, ExplosionConfig, MissileTrailConfig,
    RECOVERED_FIREBALL_LIFETIME_TICKS, RECOVERED_TRACER_VISIBLE_TICKS, SmokeConfig, SmokeFadeMode,
};
pub use runtime::EffectRuntime;
pub use types::{
    EffectDescriptor, ExplosionBurst, ExplosionBurstTiming, ImpactDecal, ImpactFragment,
    ModelEffectBasis, ModelEffectDescriptor, ShotTracer, SpriteParticle, SpriteSizeState,
};
