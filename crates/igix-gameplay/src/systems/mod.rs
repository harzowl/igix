//! Animation, combat, AI, vehicle, effect and audio gameplay runtimes.

pub(crate) mod ai;
pub(crate) mod ai_combat;
pub(crate) mod ai_damage;
pub(crate) mod ai_grenade;
pub(crate) mod ai_patrol;
pub(crate) mod ai_script;
pub(crate) mod ai_types;
pub(crate) mod animation;
pub(crate) mod audio;
pub(crate) mod breakable;
pub(crate) mod combat;
pub mod effects;
mod grenade_body;
pub(crate) mod navigation;
pub(crate) mod vehicles;

pub use ai::{AiAgent, AiSoundAction};
pub(crate) use ai_combat::delay_ticks;
pub use ai_combat::{AiCombatConfig, AiCombatState, AiMovementConfig, deterministic_unit};
pub use ai_grenade::{
    AiGrenadeExplosion, GrenadeBoxDimensions, GrenadeContactPoint, GrenadePhysics, blast_damage_at,
    step_grenade_projectile,
};
pub use ai_script::{
    AiAction, AiActionTarget, AiScriptEventType, AiScriptRuntime, AiScriptSettings,
    verify_ai_script_file, verify_ai_scripts, verify_ai_scripts_with_globals,
    verify_common_ai_scripts,
};
pub use ai_types::{AiAgentState, AiEvasiveAction, AiEvent, AiPerception, PerceptionCandidate};
pub use animation::{
    ACTION_CHANNEL_COUNT, AnimationRuntime, Mechanism, MechanismKind, MechanismState,
};
pub use audio::{
    AudioMixer, MAX_PITCH, MAX_VOICES, MIN_PITCH, MixedVoice, StreamRing, VoiceRequest,
    distance_attenuation, evaluate_curve, lateral_pan,
};
pub use breakable::{BreakableKind, BreakableObject, BreakableShard, BreakableSource};
pub use combat::{
    ActorCollisionBounds, ActorTarget, Combatant, HitOutcome, HitSurface, Inventory, WeaponRuntime,
};
pub use effects::{
    EFFECT_SPRITES, EffectDescriptor, EffectRuntime, EffectSprite, ExplosionBurst,
    ExplosionBurstTiming, ExplosionConfig, ImpactDecal, ImpactFragment, MissileTrailConfig,
    ModelEffectBasis, ModelEffectDescriptor, RECOVERED_FIREBALL_LIFETIME_TICKS,
    RECOVERED_TRACER_VISIBLE_TICKS, ShotTracer, SmokeConfig, SmokeFadeMode, SpriteParticle,
    SpriteSizeState,
};
pub(crate) use grenade_body::GrenadeBodyState;
pub use navigation::{
    NavigationGraph, NavigationPatrolCommand, NavigationPatrolStep, NavigationWaypoint,
};
pub use vehicles::{
    StationaryGunLimits, StationaryGunMount, TrainConsist, TurretMount, VehicleBody, VehicleKind,
};
