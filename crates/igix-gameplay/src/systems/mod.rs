//! Animation, combat, AI, vehicle, effect and audio gameplay runtimes.

mod ai;
mod ai_combat;
mod ai_patrol;
mod ai_script;
mod animation;
mod audio;
mod combat;
mod effects;
mod navigation;
mod vehicles;

pub use ai::{AiAgent, AiAgentState, AiEvent, AiPerception};
pub use ai_combat::{AiCombatConfig, AiCombatState, apply_agent_damage, deterministic_unit};
pub use ai_script::{
    AiAction, AiActionTarget, AiScriptEventType, AiScriptRuntime, AiScriptSettings,
    verify_ai_script_file, verify_ai_scripts, verify_ai_scripts_with_globals,
    verify_common_ai_scripts,
};
pub use animation::{
    ACTION_CHANNEL_COUNT, AnimationRuntime, Mechanism, MechanismKind, MechanismState,
};
pub use audio::{
    AudioMixer, MAX_PITCH, MAX_VOICES, MIN_PITCH, MixedVoice, StreamRing, VoiceRequest,
    distance_attenuation, evaluate_curve, lateral_pan,
};
pub use combat::{
    Combatant, HitOutcome, Inventory, WeaponRuntime, apply_damage, hitscan_fire, tick_weapon,
    weapon_runtime,
};
pub use effects::{EffectDescriptor, EffectRuntime, ExplosionBurst, SpriteParticle};
pub use navigation::{NavigationGraph, NavigationPatrolStep, NavigationWaypoint};
pub use vehicles::{StationaryGunMount, TrainConsist, TurretMount, VehicleBody, VehicleKind};
