//! Data-driven sprite particle, explosion, tracer, impact, decal and weather effects.

mod config;
mod runtime;
mod runtime_helpers;
mod types;

pub use config::{
    EFFECT_SPRITES, ENGINE_TRACER_LIFE_TICKS, EffectSprite, ExplosionConfig, SmokeConfig,
    SmokeFadeMode,
};
pub use runtime::EffectRuntime;
pub use types::{
    EffectDescriptor, ExplosionBurst, ImpactBurst, ImpactDecal, ShotTracer, SpriteParticle,
};
