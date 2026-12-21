//! Integrated Bevy-free gameplay session combining flow, player, AI and effects.

mod advance;
mod ai;
mod ai_agents;
mod ai_events;
mod ai_tasks;
mod areas;
mod combat;
mod missions;
mod objects;
mod pickups;
mod player_combat;
mod player_devices;
mod player_fire;
mod player_loadout;
mod player_projectiles;
mod presentation;
mod setup;

use std::collections::BTreeMap;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::MissionData;

use crate::definitions::{GameplayDefinitions, SoundCatalog, load_mission_sound_definitions};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    FlowHudState, MissionFlowOutcome, MissionFlowRuntime, MissionFlowTransition,
    ObjectModelSelection,
};
use crate::localization::MessageCatalog;
use crate::player::{CameraPose, CollisionWorld, PlayerController, PlayerFrame, WorldVector};
use crate::sound::SoundSampleBank;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiScriptEventType, AiScriptRuntime, AiScriptSettings,
    EffectDescriptor, EffectRuntime, NavigationGraph, StationaryGunMount,
};
use ai::{dispatch_agent_event, seed_ai_scripts};
use ai_agents::mission_ai_agents;
use player_combat::PlayerCombat;
use setup::{MissionSetup, active_difficulty, active_language};

/// Output of one integrated gameplay update.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayFrame {
    /// Player controller frame with camera pose and HUD state.
    pub player: PlayerFrame,

    /// Mission flow HUD snapshot.
    pub flow: FlowHudState,

    /// Flow transitions emitted this tick.
    pub transitions: Vec<MissionFlowTransition>,

    /// Renderer-facing effect descriptors.
    pub effects: Vec<EffectDescriptor>,

    /// Number of living AI agents.
    pub living_ai: usize,
}

/// One active guard generator spawn mapped to its AI template slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GuardSpawn {
    /// Index of the spawned guard in the session AI agent list.
    pub(super) agent_index: usize,

    /// Guard generator instance id reported back on guard death.
    pub(super) instance_id: u64,
}

/// Integrated mission gameplay session driven by recovered data scripts.
#[derive(Debug)]
pub struct GameplaySession {
    /// Canonical loaded definitions.
    definitions: GameplayDefinitions,

    /// Extracted mission data.
    mission: MissionData,

    /// Mission flow runtime.
    flow: MissionFlowRuntime,

    /// First-person player controller.
    player: PlayerController,

    /// AI agents seeded from mission placements.
    ai: Vec<AiAgent>,

    /// Mission AI script runtime aligned with the AI agent list.
    ai_scripts: AiScriptRuntime,

    /// Loaded native AI navigation graphs.
    navigation: NavigationGraph,

    /// Pristine agent template snapshots for generator respawns and retries.
    ai_templates: Vec<AiAgent>,

    /// Active guard generator spawns mapped to agent index and instance id.
    guard_spawns: BTreeMap<i32, GuardSpawn>,

    /// Transient effect runtime.
    effects: EffectRuntime,

    /// Player stationary-gun mount state.
    mount: StationaryGunMount,

    /// Spawn position for full retry reset.
    spawn_position: WorldVector,

    /// Spawn yaw for full retry reset.
    spawn_yaw: f64,

    /// Last resolved camera pose for host rendering.
    last_camera: CameraPose,

    /// Validated data root retained for manifest next-mission chaining.
    root: DataRoot,

    /// Localized status and cutscene message table.
    messages: MessageCatalog,

    /// Relative mission path such as `location0/level1`.
    mission_rel: String,

    /// Active player profile difficulty token used for AI config lookup.
    difficulty: String,

    /// Player primary weapon runtime and reserve inventory.
    player_combat: PlayerCombat,

    /// Initial mission player loadout state cloned on retry and restart.
    player_combat_template: PlayerCombat,

    /// In-flight player-thrown grenade-family projectiles.
    player_grenades: Vec<player_projectiles::PlayerGrenade>,

    /// Deployed player proximity mines.
    player_mines: Vec<player_devices::PlayerMine>,

    /// In-flight player direct-flight missiles.
    player_missiles: Vec<player_devices::PlayerMissile>,

    /// Resolved world gun and ammo pickups for this mission.
    pickups: Vec<pickups::PickupState>,

    /// Loaded mission switch and stationary-gun targets for AI task actions.
    ai_task_targets: ai_tasks::AiTaskTargets,

    /// Last observed `Game_CutsceneDelete` request serial.
    last_cutscene_deletions: u64,

    /// Loaded optional mission sound definition catalog.
    mission_sounds: Option<SoundCatalog>,

    /// Retail sample lookup across common and mission sound archives.
    sound_bank: SoundSampleBank,

    /// One-shot gameplay sound requests emitted by material, explosion and object effects.
    pending_sound_requests: Vec<crate::sound::SoundPlaybackRequest>,

    /// Monotonic synthetic source id for transient one-shot sound requests.
    next_transient_sound_id: i32,

    /// Monotonic grounded footstep counter selecting material footstep slots.
    footstep_counter: u64,
}

#[bon::bon]
impl GameplaySession {
    /// Loads definitions, mission scripts, flow, player and AI state from data.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn load(
        root: &DataRoot,
        mission_path: &MissionPath,
        spawn_position: WorldVector,
        spawn_yaw: f64,
    ) -> Result<Self, GameplayError> {
        let definitions = GameplayDefinitions::load(root)?;
        let mission = MissionData::builder()
            .root(root)
            .mission(mission_path)
            .build()
            .map_err(|error| GameplayError::from_mission(&error))?;
        let difficulty = active_difficulty(root)?;
        let language = active_language(root)?;
        let messages = MessageCatalog::builder()
            .root(root)
            .language(&language)
            .build()?;
        let mission_sounds =
            load_mission_sound_definitions(root, &mission.manifest.level_resource_path)?;
        let sound_bank = SoundSampleBank::load(root, &mission.manifest.level_resource_path)?;
        let player_combat = PlayerCombat::from_definitions(&definitions, &mission)?;
        let player_combat_template = player_combat.clone();
        let pickups = pickups::PickupState::build_all(&mission, &definitions)?;
        let setup = MissionSetup::initialize(
            root,
            mission_path.as_str(),
            &mission,
            spawn_position,
            spawn_yaw,
            &definitions,
            &difficulty,
        )?;

        let ai_templates = setup.ai.clone();

        Ok(Self {
            definitions,
            mission,
            flow: setup.flow,
            player: setup.player,
            ai: setup.ai,
            ai_scripts: setup.ai_scripts,
            navigation: setup.navigation,
            ai_templates,
            guard_spawns: BTreeMap::new(),
            effects: EffectRuntime::new(),
            mount: StationaryGunMount::detached(),
            spawn_position,
            spawn_yaw,
            last_camera: setup.last_camera,
            root: root.clone(),
            messages,
            mission_rel: mission_path.as_str().to_owned(),
            difficulty,
            player_combat,
            player_combat_template,
            player_grenades: Vec::new(),
            player_mines: Vec::new(),
            player_missiles: Vec::new(),
            pickups,
            ai_task_targets: setup.ai_task_targets,
            last_cutscene_deletions: 0,
            mission_sounds,
            sound_bank,
            pending_sound_requests: Vec::new(),
            next_transient_sound_id: 1,
            footstep_counter: 0,
        })
    }

    /// Grounds the current spawn and player feet on loaded world collision.
    pub fn settle_spawn(&mut self, world: &CollisionWorld) {
        self.player.settle_on_ground(world);
        self.spawn_position = self.player.position();
        self.last_camera = self.player.camera_pose(world);
    }

    /// Returns loaded gameplay definitions.
    #[must_use]
    pub fn definitions(&self) -> &GameplayDefinitions {
        &self.definitions
    }

    /// Returns extracted mission data.
    #[must_use]
    pub fn mission(&self) -> &MissionData {
        &self.mission
    }

    /// Returns loaded native AI navigation graphs.
    #[must_use]
    pub fn navigation(&self) -> &NavigationGraph {
        &self.navigation
    }

    /// Returns one AI agent by mission slot index.
    #[must_use]
    pub fn ai_agent(&self, index: usize) -> Option<&AiAgent> {
        self.ai.get(index)
    }

    /// Returns selected model stems for state-bearing mission objects.
    #[must_use]
    pub fn object_models(&self) -> Vec<ObjectModelSelection> {
        self.flow.object_models()
    }

    /// Returns renderer-facing descriptors for active transient effects.
    #[must_use]
    pub fn effect_descriptors(&self) -> Vec<EffectDescriptor> {
        self.effects.descriptors()
    }

    /// Returns the current mission-flow HUD snapshot.
    #[must_use]
    pub fn flow_hud(&self) -> FlowHudState {
        self.flow.hud()
    }

    /// Returns the loaded localized message catalog.
    #[must_use]
    pub fn message_catalog(&self) -> &MessageCatalog {
        &self.messages
    }

    /// Resolves one status-message text key through the localized catalog.
    #[must_use]
    pub fn localized_message_text(&self, key: &str) -> Option<&str> {
        self.messages.get(key)
    }

    /// Returns current player health ratio.
    #[must_use]
    pub fn health(&self) -> f32 {
        self.player.health()
    }

    /// Returns living AI agent count.
    #[must_use]
    pub fn living_ai(&self) -> usize {
        self.ai
            .iter()
            .filter(|agent| agent.state != AiAgentState::Dead)
            .count()
    }

    /// Returns the number of AI agents bound to loaded mission scripts.
    #[must_use]
    pub fn ai_script_count(&self) -> usize {
        self.ai_scripts.loaded_count()
    }

    /// Returns the number of mission AI script files loaded.
    #[must_use]
    pub fn ai_mission_script_count(&self) -> usize {
        self.ai_scripts.mission_script_count()
    }

    /// Returns the number of common AI profile script files loaded.
    #[must_use]
    pub fn ai_common_script_count(&self) -> usize {
        self.ai_scripts.common_script_count()
    }

    /// Returns one agent's AI script configuration snapshot.
    #[must_use]
    pub fn ai_script_settings(&self, agent_index: usize) -> Option<AiScriptSettings> {
        self.ai_scripts.settings(agent_index)
    }

    /// Dispatches one scripted AI event to one agent and applies its actions.
    pub fn dispatch_ai_event(
        &mut self,
        agent_index: usize,
        event_type: AiScriptEventType,
        event_position: WorldVector,
    ) -> Result<Vec<AiAction>, GameplayError> {
        if agent_index >= self.ai.len() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.mission_rel,
                format!("AI agent index {agent_index} is out of range"),
            ));
        }

        let actions = {
            let agent = &mut self.ai[agent_index];

            dispatch_agent_event(
                agent,
                agent_index,
                &mut self.ai_scripts,
                &self.navigation,
                &self.ai_task_targets,
                event_type,
                event_position,
            )?
        };

        self.reconcile_guard_deaths()?;
        self.sync_ai_detection()?;

        Ok(actions)
    }

    /// Handles Enter for failure retry or completed mission outcome.
    pub fn handle_enter(&mut self) -> MissionFlowOutcome {
        let outcome = self.flow.outcome();

        match outcome {
            MissionFlowOutcome::Failed => {
                self.retry();

                MissionFlowOutcome::Running
            }
            other => other,
        }
    }

    /// Restarts flow, player, effects and AI scripts from mission start.
    pub fn retry(&mut self) {
        self.flow.restart();
        self.last_cutscene_deletions = 0;

        self.player = PlayerController::builder()
            .position(self.spawn_position)
            .yaw_degrees(self.spawn_yaw)
            .build();
        self.reset_transient_runtime();
        self.ai = mission_ai_agents(
            &self.mission,
            self.spawn_position,
            self.spawn_yaw,
            &self.definitions,
            &self.difficulty,
        );
        self.ai_templates = self.ai.clone();
        self.guard_spawns.clear();
        self.ai_scripts.reset_for_mission(&self.mission);

        let _seeded = seed_ai_scripts(
            &mut self.ai,
            &mut self.ai_scripts,
            &self.navigation,
            &self.ai_task_targets,
        );
    }

    /// Updates a task position by its raw mission task index.
    pub fn set_task_position_by_raw_index(&mut self, raw_task_index: usize, position: WorldVector) {
        let Some(task) = self.mission.raw_tasks.get(raw_task_index) else {
            return;
        };

        if task.task_id >= 0 {
            self.flow.set_task_position(task.task_id, position);
        }
    }
}
