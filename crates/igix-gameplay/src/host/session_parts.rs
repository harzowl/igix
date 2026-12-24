//! Gameplay session state component records.

use std::collections::{BTreeMap, BTreeSet};

use igix_assets::DataRoot;
use igix_mission::MissionData;

use crate::definitions::{GameplayDefinitions, SoundCatalog};
use crate::flow::MissionFlowRuntime;
use crate::localization::MessageCatalog;
use crate::player::{CameraPose, PlayerController, WorldVector};
use crate::player_profile::{ActivePlayerProfile, GameplayAudioSettings};
use crate::random::PseudoRandomState;
use crate::sound::SoundSampleBank;
use crate::systems::{
    AiAgent, AiScriptRuntime, EffectRuntime, NavigationGraph, StationaryGunMount,
};

use super::input_recording::InputJournal;
use super::player_combat::PlayerCombat;

/// One active guard generator spawn mapped to its AI template slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GuardSpawn {
    /// Index of the spawned guard in the session AI agent list.
    pub(super) agent_index: usize,

    /// Guard generator instance id reported back on guard death.
    pub(super) instance_id: u64,
}

/// Accumulated retail glass damage and randomized shatter threshold for one pane.
#[derive(Debug, Clone, Copy)]
pub(super) struct GlassDamageState {
    /// Sum of weapon damage factors applied to this glass placement.
    pub(super) accumulated: f32,

    /// Randomized break threshold selected when the glass placement initialized.
    pub(super) threshold: f32,
}

/// Runtime tick markers, event cursors and breakable damage state.
#[derive(Debug, Default)]
pub struct GameplaySessionRuntimeTrackers {
    /// Last observed `Game_CutsceneDelete` request serial.
    pub(super) last_cutscene_deletions: u64,

    /// Last gameplay tick that dispatched recurring AI idle script events.
    pub(super) last_ai_idle_tick: u64,

    /// Fractional 30 Hz combat update tick accumulator.
    pub(super) combat_tick_remainder: f64,

    /// Monotonic revision incremented for each retry or mission advance.
    pub(super) mission_revision: u64,

    /// Glass damage accumulation and thresholds keyed by placement tag.
    pub(super) glass_damage: BTreeMap<u32, GlassDamageState>,
}

/// Mission path, profile difficulty and optional mission sound catalog.
#[derive(Debug)]
pub struct GameplaySessionMissionContext {
    /// Relative mission path such as `location0/level1`.
    pub(super) rel: String,

    /// Active player profile difficulty token used for AI config lookup.
    pub(super) difficulty: String,

    /// Loaded optional mission sound definition catalog.
    pub(super) sounds: Option<SoundCatalog>,
}

/// Mutable mission agent, spawn, pickup and sound state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionDynamicState {
    /// AI agents seeded from mission placements.
    pub(super) ai: Vec<AiAgent>,

    /// Pristine agent template snapshots for generator respawns and retries.
    pub(super) ai_templates: Vec<AiAgent>,

    /// Active guard generator spawns mapped to agent index and instance id.
    pub(super) guard_spawns: BTreeMap<i32, GuardSpawn>,

    /// Spawn yaw for full retry reset.
    pub(super) spawn_yaw: f64,

    /// Loaded mission context, difficulty and optional sound catalog.
    pub(super) mission_context: GameplaySessionMissionContext,

    /// In-flight player-thrown grenade-family projectiles.
    pub(super) player_grenades: Vec<super::player_projectiles::PlayerGrenade>,

    /// Deployed player proximity mines.
    pub(super) player_mines: Vec<super::player_devices::PlayerMine>,

    /// In-flight player direct-flight missiles.
    pub(super) player_missiles: Vec<super::player_devices::PlayerMissile>,

    /// Resolved world gun and ammo pickups for this mission.
    pub(super) pickups: Vec<super::pickups::PickupState>,

    /// Tick markers and event cursors for gameplay updates.
    pub(super) runtime_trackers: GameplaySessionRuntimeTrackers,

    /// Loaded electric-fence shock volumes in mission task order.
    pub(super) fence_hazards: Vec<crate::player::FenceHazard>,

    /// Destructible world-object placement tags broken in this mission attempt.
    pub(super) broken_world_objects: BTreeSet<u32>,
}

/// Active automatic-weapon looping sound state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerFireLoopSound {
    /// Weapon whose loaded loop sample is active.
    pub(super) weapon_id: i32,

    /// Authored looping fire sound definition name.
    pub(super) sound_name: String,

    /// Render-local emitter position.
    pub(super) position: WorldVector,

    /// Monotonic playback generation for the active loop.
    pub(super) generation: u64,
}

/// Pending sound requests, transient ids and footstep counter for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionSoundState {
    /// One-shot gameplay sound requests emitted by material, explosion and object effects.
    pub(super) pending_sound_requests: Vec<crate::sound::SoundPlaybackRequest>,

    /// Monotonic synthetic source id for transient one-shot sound requests.
    pub(super) next_transient_sound_id: i32,

    /// Monotonic grounded footstep counter selecting material footstep slots.
    pub(super) footstep_counter: u64,

    /// Currently active automatic-weapon fire loop sound.
    pub(super) player_fire_loop: Option<PlayerFireLoopSound>,

    /// Next monotonic generation for a restarted fire loop voice.
    pub(super) next_fire_loop_generation: u64,
}

/// Data root, combat, AI target and sound-bank runtime state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionRuntimeFields {
    /// Validated data root retained for manifest next-mission chaining.
    pub(super) root: DataRoot,

    /// Localized status and cutscene message table.
    pub(super) messages: MessageCatalog,

    /// Active profile, content-control and initial audio options.
    pub(super) profile: GameplaySessionProfileFields,

    /// Player primary weapon runtime and reserve inventory.
    pub(super) player_combat: PlayerCombat,

    /// Initial mission player loadout state cloned on retry and restart.
    pub(super) player_combat_template: PlayerCombat,

    /// Loaded mission switch and stationary-gun targets for AI task actions.
    pub(super) ai_task_targets: super::ai_tasks::AiTaskTargets,

    /// Active `HumanPlayerInput` recording or playback journal.
    pub(super) input_journal: Option<InputJournal>,

    /// Retail sample lookup across common and mission sound archives.
    pub(super) sound_bank: SoundSampleBank,

    /// Deterministic random state for player firing spread and recoil.
    pub(super) combat_random: PseudoRandomState,

    /// Loaded model geometry anchors and collision bounds.
    pub(super) model_geometry: GameplaySessionModelGeometryFields,
}

/// Loaded model-derived anchors and collision geometry provided by the host.
#[derive(Debug, Default)]
pub struct GameplaySessionModelGeometryFields {
    /// Loaded gun-model point 3 anchors keyed by authored weapon id.
    pub(super) weapon_model_points: BTreeMap<i32, WorldVector>,

    /// Loaded gun-model point 2 firing anchors keyed by authored weapon id.
    pub(super) weapon_launch_points: BTreeMap<i32, WorldVector>,

    /// Loaded model magic vertices keyed by model stem for physics contact points.
    pub(super) model_magic_vertices: BTreeMap<String, Vec<WorldVector>>,

    /// Loaded character-model collision spheres keyed by soldier raw task index.
    pub(super) actor_collision_bounds: BTreeMap<usize, crate::systems::ActorCollisionBounds>,

    /// Destructible world objects keyed by collision placement tag.
    pub(super) breakable_objects: BTreeMap<u32, crate::systems::BreakableObject>,
}

/// Last resolved camera pose for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionCameraFields {
    /// Last resolved camera pose for host rendering.
    pub(super) last_camera: CameraPose,
}

/// Spawn position retained for gameplay-session retry resets.
#[derive(Debug)]
pub struct GameplaySessionSpawnFields {
    /// Spawn position for full retry reset.
    pub(super) spawn_position: WorldVector,
}

/// Player stationary-gun mount state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionMountFields {
    /// Player stationary-gun mount state.
    pub(super) mount: StationaryGunMount,

    /// Loaded stationary gun sites resolved from mission data.
    pub(super) sites: Vec<super::stationary_gun::StationaryGunSite>,

    /// Whether the interaction input was held on the previous processed tick.
    pub(super) interact_held: bool,
}

/// Transient effect runtime state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionEffectFields {
    /// Transient effect runtime.
    pub(super) effects: EffectRuntime,

    /// Active ejected gun casings simulated on fixed update ticks.
    pub(super) casings: Vec<super::player_casings::PlayerCasing>,

    /// Fractional casing update tick accumulator.
    pub(super) casing_tick_remainder: f64,

    /// Queued radial explosions awaiting world-object blast consumption.
    pub(super) pending_explosion_events: Vec<crate::host::ExplosionEvent>,
}

/// Loaded navigation graph state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionNavigationFields {
    /// Loaded native AI navigation graphs.
    pub(super) navigation: NavigationGraph,
}

/// Mission AI script runtime state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionAiScriptFields {
    /// Mission AI script runtime aligned with the AI agent list.
    pub(super) ai_scripts: AiScriptRuntime,
}

/// First-person player controller state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionPlayerFields {
    /// First-person player controller.
    pub(super) player: PlayerController,
}

/// Active profile and content-control state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionProfileFields {
    /// Effective profile loaded from the selected configuration script.
    pub(super) active_profile: ActivePlayerProfile,

    /// Initial audio channel options reapplied on retry and mission advance.
    pub(super) audio: GameplayAudioSettings,

    /// Whether a non-empty content-control password has been unlocked.
    pub(super) content_control_unlocked: bool,
}

/// Mission flow runtime state for a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionFlowFields {
    /// Mission flow runtime.
    pub(super) flow: MissionFlowRuntime,
}

/// Extracted mission data retained by a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionMissionFields {
    /// Extracted mission data.
    pub(super) mission: MissionData,
}

/// Canonical loaded definitions retained by a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionDefinitionFields {
    /// Canonical loaded definitions.
    pub(super) definitions: GameplayDefinitions,
}

/// Nested dynamic and sound state maintained by a gameplay session.
#[derive(Debug)]
pub struct GameplaySessionState {
    /// Dynamic AI, pickup and progression state.
    pub(super) dynamic_state: GameplaySessionDynamicState,

    /// Static load and configuration state.
    pub(super) sound_state: GameplaySessionSoundState,
}
