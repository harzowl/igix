//! Animation, combat, AI, vehicle, effect and audio gameplay runtimes.

mod ai;
mod ai_combat;
mod ai_damage;
mod ai_grenade;
mod ai_patrol;
mod ai_script;
mod ai_types;
mod animation;
mod audio;
mod combat;
mod effects;
mod navigation;
mod vehicles;

pub use ai::AiAgent;
pub(crate) use ai_combat::delay_ticks;
pub use ai_combat::{
    AiCombatConfig, AiCombatState, AiMovementConfig, advance_evasive, deterministic_unit,
};
pub use ai_damage::apply_agent_damage;
pub use ai_grenade::{
    AiGrenadeExplosion, GrenadePhysics, advance_grenade, blast_damage_at, grenade_position,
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
pub use combat::{
    ActorTarget, Combatant, HitOutcome, Inventory, WeaponRuntime, apply_damage, hitscan_fire,
    tick_weapon, weapon_runtime,
};
pub use effects::ENGINE_TRACER_LIFE_TICKS;
pub use effects::{
    EFFECT_SPRITES, EffectDescriptor, EffectRuntime, EffectSprite, ExplosionBurst, ExplosionConfig,
    ImpactBurst, ImpactDecal, ShotTracer, SmokeConfig, SmokeFadeMode, SpriteParticle,
};
pub use navigation::{NavigationGraph, NavigationPatrolStep, NavigationWaypoint};
pub use vehicles::{StationaryGunMount, TrainConsist, TurretMount, VehicleBody, VehicleKind};
