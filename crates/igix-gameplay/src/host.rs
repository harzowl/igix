//! Integrated Bevy-free gameplay session combining flow, player, AI and effects.

mod advance;
mod ai;
mod ai_agents;
mod ai_events;
mod ai_tasks;
mod areas;
mod combat;
mod explosion_events;
mod fences;
mod input_recording;
mod missions;
mod objects;
mod pickups;
mod player_casings;
mod player_combat;
mod player_devices;
mod player_fire;
mod player_loadout;
mod player_m203;
mod player_projectiles;
mod presentation;
mod profile_options;
mod setup;
mod stationary_gun;

use std::collections::BTreeMap;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::MissionData;

use crate::definitions::{GameplayDefinitions, load_mission_sound_definitions};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    FlowHudState, MissionFlowOutcome, MissionFlowTransition, ObjectModelSelection, TaskRotation,
};
use crate::localization::MessageCatalog;
use crate::player::{CollisionWorld, PlayerController, PlayerFrame, WorldVector};
use crate::player_profile::ActivePlayerProfile;
use crate::sound::SoundSampleBank;
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiScriptEventType, AiScriptSettings, EffectDescriptor,
    EffectRuntime, NavigationGraph, StationaryGunMount,
};
use ai::{dispatch_agent_event, seed_ai_scripts};
use ai_agents::mission_ai_agents;
use player_combat::PlayerCombat;
use setup::MissionSetup;

#[cfg(test)]
pub(crate) use input_recording::encode_player_inputs;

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

mod session_parts;

pub use explosion_events::ExplosionEvent;
pub use session_parts::{
    GameplaySessionAiScriptFields, GameplaySessionCameraFields, GameplaySessionDefinitionFields,
    GameplaySessionDynamicState, GameplaySessionEffectFields, GameplaySessionFlowFields,
    GameplaySessionMissionContext, GameplaySessionMissionFields, GameplaySessionMountFields,
    GameplaySessionNavigationFields, GameplaySessionPlayerFields, GameplaySessionProfileFields,
    GameplaySessionRuntimeFields, GameplaySessionRuntimeTrackers, GameplaySessionSoundState,
    GameplaySessionSpawnFields, GameplaySessionState,
};
use session_parts::{GameplaySessionModelGeometryFields, GuardSpawn};

/// Integrated mission gameplay session driven by recovered data scripts.
#[derive(Debug)]
pub struct GameplaySession {
    /// Canonical loaded definitions retained by a gameplay session.
    session_definitions: GameplaySessionDefinitionFields,

    /// Extracted mission data retained by a gameplay session.
    session_mission: GameplaySessionMissionFields,

    /// Mission flow runtime state for a gameplay session.
    session_flow: GameplaySessionFlowFields,

    /// First-person player controller state for a gameplay session.
    session_player: GameplaySessionPlayerFields,

    /// Mission AI script runtime state for a gameplay session.
    session_ai_scripts: GameplaySessionAiScriptFields,

    /// Loaded navigation graph state for a gameplay session.
    session_navigation: GameplaySessionNavigationFields,

    /// Transient effect runtime state for a gameplay session.
    session_effects: GameplaySessionEffectFields,

    /// Player stationary-gun mount state for a gameplay session.
    session_mount: GameplaySessionMountFields,

    /// Spawn position retained for gameplay-session retry resets.
    session_spawn: GameplaySessionSpawnFields,

    /// Last resolved camera pose for a gameplay session.
    session_camera: GameplaySessionCameraFields,

    /// Data root, combat, AI target and sound-bank runtime state for a gameplay session.
    session_runtime: GameplaySessionRuntimeFields,

    /// Nested dynamic and sound state maintained by a gameplay session.
    state: GameplaySessionState,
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
        let active_profile = ActivePlayerProfile::load(root)?;
        let audio = active_profile.audio_settings();
        let profile_path = active_profile
            .source_path
            .as_deref()
            .unwrap_or("config.qvm");

        audio.validate(profile_path)?;

        let definitions = GameplayDefinitions::load(root)?;
        let mission = MissionData::builder()
            .root(root)
            .mission(mission_path)
            .build()
            .map_err(|error| GameplayError::from_mission(&error))?;
        let difficulty = active_profile.profile.player_core.difficulty.clone();
        let language = active_profile.profile.player_core.language.clone();
        let messages = MessageCatalog::builder()
            .root(root)
            .language(&language)
            .build()?;
        let mission_sounds = load_mission_sound_definitions(
            root,
            &mission.world_state.manifest.level_resource_path,
        )?;
        let sound_bank =
            SoundSampleBank::load(root, &mission.world_state.manifest.level_resource_path)?;
        let player_combat = PlayerCombat::from_definitions(&definitions, &mission)?;
        let player_combat_template = player_combat.clone();
        let pickups = pickups::PickupState::build_all(&mission, &definitions)?;
        let stationary_guns = stationary_gun::StationaryGunSite::build_all(&mission, &definitions)?;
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
        let mut session = Self {
            session_definitions: GameplaySessionDefinitionFields { definitions },
            session_mission: GameplaySessionMissionFields { mission },
            session_flow: GameplaySessionFlowFields { flow: setup.flow },
            session_player: GameplaySessionPlayerFields {
                player: setup.player,
            },
            session_ai_scripts: GameplaySessionAiScriptFields {
                ai_scripts: setup.ai_scripts,
            },
            session_navigation: GameplaySessionNavigationFields {
                navigation: setup.navigation,
            },
            session_effects: GameplaySessionEffectFields {
                effects: EffectRuntime::new(),
                casings: Vec::new(),
                casing_tick_remainder: 0.0,
                pending_explosion_events: Vec::new(),
            },
            session_mount: GameplaySessionMountFields {
                mount: StationaryGunMount::detached(),
                sites: stationary_guns,
                interact_held: false,
            },
            session_spawn: GameplaySessionSpawnFields { spawn_position },
            session_camera: GameplaySessionCameraFields {
                last_camera: setup.last_camera,
            },
            session_runtime: GameplaySessionRuntimeFields {
                root: root.clone(),
                messages,
                profile: GameplaySessionProfileFields {
                    active_profile,
                    audio,
                    content_control_unlocked: false,
                },
                player_combat,
                player_combat_template,
                ai_task_targets: setup.ai_task_targets,
                input_journal: setup.input_journal,
                sound_bank,
                combat_random: crate::random::PseudoRandomState::seeded(0),
                model_geometry: GameplaySessionModelGeometryFields::default(),
            },
            state: GameplaySessionState {
                dynamic_state: GameplaySessionDynamicState {
                    ai: setup.ai,
                    ai_templates,
                    guard_spawns: BTreeMap::new(),
                    spawn_yaw,
                    mission_context: GameplaySessionMissionContext {
                        rel: mission_path.as_str().to_owned(),
                        difficulty,
                        sounds: mission_sounds,
                    },
                    player_grenades: Vec::new(),
                    player_mines: Vec::new(),
                    player_missiles: Vec::new(),
                    pickups,
                    runtime_trackers: GameplaySessionRuntimeTrackers::default(),
                    fence_hazards: Vec::new(),
                },
                sound_state: GameplaySessionSoundState {
                    pending_sound_requests: Vec::new(),
                    next_transient_sound_id: 1,
                    footstep_counter: 0,
                    player_fire_loop: None,
                    next_fire_loop_generation: 1,
                },
            },
        };

        session.apply_profile_options();
        session.queue_pending_ai_sounds();

        Ok(session)
    }

    /// Grounds the current spawn and player feet on loaded world collision.
    pub fn settle_spawn(&mut self, world: &CollisionWorld) {
        self.session_player.player.settle_on_ground(world);
        self.session_spawn.spawn_position = self.session_player.player.position();
        self.session_camera.last_camera = self.session_player.player.camera_pose(world);
    }

    /// Applies loaded QMaterial camera-sweep pass-through flags to collision.
    pub fn configure_camera_collision(&self, world: &mut CollisionWorld) {
        for material in &self.session_definitions.definitions.materials {
            world.set_camera_pass_through_material(material.index, material.camera_pass_through());
        }
    }

    /// Returns loaded gameplay definitions.
    #[must_use]
    pub fn definitions(&self) -> &GameplayDefinitions {
        &self.session_definitions.definitions
    }

    /// Returns extracted mission data.
    #[must_use]
    pub fn mission(&self) -> &MissionData {
        &self.session_mission.mission
    }

    /// Returns loaded native AI navigation graphs.
    #[must_use]
    pub fn navigation(&self) -> &NavigationGraph {
        &self.session_navigation.navigation
    }

    /// Returns one AI agent by mission slot index.
    #[must_use]
    pub fn ai_agent(&self, index: usize) -> Option<&AiAgent> {
        self.state.dynamic_state.ai.get(index)
    }

    /// Returns selected model stems for state-bearing mission objects.
    #[must_use]
    pub fn object_models(&self) -> Vec<ObjectModelSelection> {
        self.session_flow.flow.object_models()
    }

    /// Returns live hostile target positions for loaded rocket pods.
    #[must_use]
    pub fn rocket_pod_targets(&self) -> Vec<WorldVector> {
        let mut targets = Vec::new();
        let player = self.session_camera.last_camera.position;

        if player.x.is_finite() && player.y.is_finite() && player.z.is_finite() {
            targets.push(player);
        }

        for agent in &self.state.dynamic_state.ai {
            if agent.state != crate::systems::AiAgentState::Dead
                && agent.position.x.is_finite()
                && agent.position.y.is_finite()
                && agent.position.z.is_finite()
            {
                targets.push(agent.position);
            }
        }

        targets
    }

    /// Returns renderer-facing descriptors for active transient effects.
    #[must_use]
    pub fn effect_descriptors(&self) -> Vec<EffectDescriptor> {
        self.session_effects.effects.descriptors()
    }

    /// Returns renderer-facing descriptors for active transient effect models.
    #[must_use]
    pub fn effect_model_descriptors(&self) -> Vec<crate::systems::ModelEffectDescriptor> {
        let mut descriptors = self.casing_model_descriptors();

        descriptors.extend(self.m203_model_descriptors());

        descriptors
    }

    /// Installs loaded gun-model point 3 anchors keyed by weapon id.
    ///
    /// Callers provide the camera-local anchor transformed from each weapon's
    /// loaded `Gun Model` `MVTX` record 3. Firing a weapon with an authored
    /// `Casing Model` fails closed when its anchor is absent.
    pub fn set_weapon_model_points(&mut self, points: BTreeMap<i32, WorldVector>) {
        self.session_runtime.model_geometry.weapon_model_points = points;
    }

    /// Installs loaded gun-model point 2 firing anchors keyed by weapon id.
    ///
    /// Callers provide the camera-local anchor transformed from each weapon's
    /// loaded `Gun Model` `MVTX` record 2. Player grenade and missile launch
    /// fail closed when the active weapon has no loaded firing anchor.
    pub fn set_weapon_launch_points(&mut self, points: BTreeMap<i32, WorldVector>) {
        self.session_runtime.model_geometry.weapon_launch_points = points;
    }

    /// Installs loaded model magic vertices keyed by model stem.
    ///
    /// Callers provide each loaded model's base `MVTX` points in model-local
    /// metres. Grenade physics contact points fail closed when their referenced
    /// model magic vertex is absent.
    pub fn set_model_magic_vertices(&mut self, vertices: BTreeMap<String, Vec<WorldVector>>) {
        self.session_runtime.model_geometry.model_magic_vertices = vertices;
    }

    /// Installs loaded character-model collision spheres keyed by soldier raw
    /// task index. Firing at a living AI whose bounds are absent fails closed.
    pub fn set_actor_collision_bounds(
        &mut self,
        bounds: BTreeMap<usize, crate::systems::ActorCollisionBounds>,
    ) {
        self.session_runtime.model_geometry.actor_collision_bounds = bounds;
    }

    /// Returns the current mission-flow HUD snapshot.
    #[must_use]
    pub fn flow_hud(&self) -> FlowHudState {
        self.session_flow.flow.hud()
    }

    /// Installs loaded fence shock volumes resolved from mission models.
    ///
    /// Callers must provide one geometry per mission `Fence` record that can
    /// become active; the host builds them from placed model `MVTX` anchors.
    pub fn set_fence_hazards(&mut self, hazards: Vec<crate::player::FenceHazard>) {
        self.state.dynamic_state.fence_hazards = hazards;
    }

    /// Returns the loaded localized message catalog.
    #[must_use]
    pub fn message_catalog(&self) -> &MessageCatalog {
        &self.session_runtime.messages
    }

    /// Resolves one status-message text key through the localized catalog.
    #[must_use]
    pub fn localized_message_text(&self, key: &str) -> Option<&str> {
        self.session_runtime.messages.get(key)
    }

    /// Returns current player health ratio.
    #[must_use]
    pub fn health(&self) -> f32 {
        self.session_player.player.health_ratio()
    }

    /// Returns living AI agent count.
    #[must_use]
    pub fn living_ai(&self) -> usize {
        self.state
            .dynamic_state
            .ai
            .iter()
            .filter(|agent| agent.state != AiAgentState::Dead)
            .count()
    }

    /// Returns the number of AI agents bound to loaded mission scripts.
    #[must_use]
    pub fn ai_script_count(&self) -> usize {
        self.session_ai_scripts.ai_scripts.loaded_count()
    }

    /// Returns the number of mission AI script files loaded.
    #[must_use]
    pub fn ai_mission_script_count(&self) -> usize {
        self.session_ai_scripts.ai_scripts.mission_script_count()
    }

    /// Returns the number of common AI profile script files loaded.
    #[must_use]
    pub fn ai_common_script_count(&self) -> usize {
        self.session_ai_scripts.ai_scripts.common_script_count()
    }

    /// Returns one agent's AI script configuration snapshot.
    #[must_use]
    pub fn ai_script_settings(&self, agent_index: usize) -> Option<AiScriptSettings> {
        self.session_ai_scripts.ai_scripts.settings(agent_index)
    }

    /// Dispatches one scripted AI event to one agent and applies its actions.
    pub fn dispatch_ai_event(
        &mut self,
        agent_index: usize,
        event_type: AiScriptEventType,
        event_position: WorldVector,
    ) -> Result<Vec<AiAction>, GameplayError> {
        if agent_index >= self.state.dynamic_state.ai.len() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.state.dynamic_state.mission_context.rel,
                format!("AI agent index {agent_index} is out of range"),
            ));
        }

        let actions = {
            let agent = &mut self.state.dynamic_state.ai[agent_index];

            dispatch_agent_event(
                agent,
                agent_index,
                &mut self.session_ai_scripts.ai_scripts,
                &self.session_navigation.navigation,
                &self.session_runtime.ai_task_targets,
                event_type,
                event_position,
            )?
        };

        self.queue_pending_ai_sounds();
        self.reconcile_guard_deaths()?;
        self.sync_ai_detection()?;

        Ok(actions)
    }

    /// Handles Enter for failure retry or completed mission outcome.
    pub fn handle_enter(&mut self) -> MissionFlowOutcome {
        let outcome = self.session_flow.flow.outcome();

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
        self.session_flow.flow.restart();
        self.apply_profile_options();
        self.state.dynamic_state.runtime_trackers.mission_revision = self
            .state
            .dynamic_state
            .runtime_trackers
            .mission_revision
            .wrapping_add(1);

        self.session_player.player = PlayerController::new(self.session_spawn.spawn_position)
            .motion_state(
                crate::player::controller::PlayerControllerMotionState::new(
                    self.state.dynamic_state.spawn_yaw,
                )
                .build(),
            )
            .build();
        self.session_player.player.set_max_health(
            self.session_definitions
                .definitions
                .player
                .general
                .max_health(),
        );
        self.session_camera.last_camera = self
            .session_player
            .player
            .camera_pose(&CollisionWorld::default());
        self.reset_transient_runtime();
        self.state.dynamic_state.ai = mission_ai_agents(
            &self.session_mission.mission,
            self.session_spawn.spawn_position,
            self.state.dynamic_state.spawn_yaw,
            &self.session_definitions.definitions,
            &self.state.dynamic_state.mission_context.difficulty,
        )
        .expect("validated mission AI agents");
        self.state.dynamic_state.guard_spawns.clear();
        self.session_ai_scripts
            .ai_scripts
            .reset_for_mission(&self.session_mission.mission);

        let _seeded = seed_ai_scripts(
            &mut self.state.dynamic_state.ai,
            &mut self.session_ai_scripts.ai_scripts,
            &self.session_navigation.navigation,
            &self.session_runtime.ai_task_targets,
        );

        self.state.dynamic_state.ai_templates = self.state.dynamic_state.ai.clone();
        self.queue_pending_ai_sounds();
    }

    /// Updates a task position by its raw mission task index.
    pub fn set_task_position_by_raw_index(&mut self, raw_task_index: usize, position: WorldVector) {
        let Some(task_id) = self.task_id_for_raw_index(raw_task_index) else {
            return;
        };

        self.session_flow.flow.set_task_position(task_id, position);
    }

    /// Updates a task pose by its raw mission task index.
    pub fn set_task_pose_by_raw_index(
        &mut self,
        raw_task_index: usize,
        position: WorldVector,
        rotation: TaskRotation,
    ) {
        let Some(task_id) = self.task_id_for_raw_index(raw_task_index) else {
            return;
        };

        self.session_flow
            .flow
            .set_task_pose(task_id, position, rotation);
    }

    /// Seeds a task's initial position by its raw mission task index.
    pub fn seed_task_position_by_raw_index(
        &mut self,
        raw_task_index: usize,
        position: WorldVector,
    ) {
        let Some(task_id) = self.task_id_for_raw_index(raw_task_index) else {
            return;
        };

        self.session_flow.flow.seed_task_position(task_id, position);
    }

    /// Seeds a task's initial rotation by its raw mission task index.
    pub fn seed_task_rotation_by_raw_index(
        &mut self,
        raw_task_index: usize,
        rotation: TaskRotation,
    ) {
        let Some(task_id) = self.task_id_for_raw_index(raw_task_index) else {
            return;
        };

        self.session_flow.flow.seed_task_rotation(task_id, rotation);
    }

    /// Resolves the script task id for one raw mission task index.
    fn task_id_for_raw_index(&self, raw_task_index: usize) -> Option<i32> {
        let task = self
            .session_mission
            .mission
            .world_state
            .raw_tasks
            .get(raw_task_index)?;

        (task.task_id >= 0).then_some(task.task_id)
    }
}
