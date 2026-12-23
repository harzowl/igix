//! Data-driven sprite particle, explosion, tracer, impact, decal and weather effects.

pub mod config;
pub(crate) mod runtime;
pub(crate) mod runtime_helpers;
pub mod types;

pub use config::{
    EFFECT_SPRITES, ENGINE_TRACER_LIFE_TICKS, EffectSprite, ExplosionConfig, MissileTrailConfig,
    SmokeConfig, SmokeFadeMode,
};
pub use runtime::EffectRuntime;
pub use types::{
    EffectDescriptor, ExplosionBurst, ExplosionBurstTiming, ImpactBurst, ImpactDecal,
    ModelEffectBasis, ModelEffectDescriptor, ShotTracer, SpriteParticle, SpriteSizeState,
};
