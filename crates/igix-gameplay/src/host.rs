//! Integrated Bevy-free gameplay session combining flow, player, AI and effects.

mod ai;
mod ai_agents;
mod combat;
mod objects;
mod setup;

use std::collections::BTreeMap;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::{MissionData, load_mission};

use crate::definitions::{GameplayDefinitions, load_gameplay_definitions};
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    FlowHudState, MissionFlowOutcome, MissionFlowRuntime, MissionFlowTransition,
    ObjectModelSelection,
};
use crate::player::{
    CameraPose, CollisionWorld, InteractionTarget, PlayerController, PlayerFrame, PlayerHud,
    PlayerInput, WorldVector,
};
use crate::systems::{
    AiAction, AiAgent, AiAgentState, AiScriptEventType, AiScriptRuntime, AiScriptSettings,
    EffectDescriptor, EffectRuntime, NavigationGraph, StationaryGunMount,
};
use ai::{apply_ai_actions, seed_ai_scripts};
use ai_agents::mission_ai_agents;
use setup::{active_difficulty, find_mission_path, initialize_mission, mission_spawn};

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
    guard_spawns: BTreeMap<i32, (usize, u64)>,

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

    /// Relative mission path such as `location0/level1`.
    mission_rel: String,

    /// Active player profile difficulty token used for AI config lookup.
    difficulty: String,
}

impl GameplaySession {
    /// Loads definitions, mission scripts, flow, player and AI state from data.
    pub fn load(
        root: &DataRoot,
        mission_path: &MissionPath,
        spawn_position: WorldVector,
        spawn_yaw: f64,
    ) -> Result<Self, GameplayError> {
        let definitions = load_gameplay_definitions(root)?;
        let mission = load_mission(root, mission_path)
            .map_err(|error| GameplayError::from_mission(&error))?;
        let difficulty = active_difficulty(root)?;
        let setup = initialize_mission(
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
            mission_rel: mission_path.as_str().to_owned(),
            difficulty,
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
        let Some(agent) = self.ai.get(agent_index) else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.mission_rel,
                format!("AI agent index {agent_index} is out of range"),
            ));
        };
        let position = agent.position;
        let yaw = agent.yaw_degrees;
        let actions = self.ai_scripts.dispatch_event(
            agent_index,
            event_type,
            event_position,
            position,
            yaw,
        )?;

        if let Some(agent) = self.ai.get_mut(agent_index) {
            apply_ai_actions(agent, &actions, &self.navigation);
        }

        self.reconcile_guard_deaths()?;
        self.sync_ai_detection()?;

        Ok(actions)
    }

    /// Advances one reference fixed-step gameplay tick.
    pub fn step(
        &mut self,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
    ) -> Result<GameplayFrame, GameplayError> {
        self.advance(1.0 / 30.0, input, targets, world)
    }

    /// Advances gameplay every frame using a real elapsed delta in seconds.
    pub fn advance(
        &mut self,
        delta_seconds: f64,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        world: &CollisionWorld,
    ) -> Result<GameplayFrame, GameplayError> {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };
        let disabled_input = PlayerInput::default();
        let active_input = if self.flow.player_input_enabled() {
            input
        } else {
            &disabled_input
        };
        let player = self.player.step_delta(
            active_input,
            &self.definitions.player.general,
            &self.definitions.locomotion,
            targets,
            world,
            delta,
        );

        self.last_camera = player.camera;

        let player_dead = player.hud.health <= 0.0;

        for record in &self.mission.human_players {
            self.flow
                .set_task_flag("HumanPlayer", record.header.task_id, "isDead", player_dead)?;
        }

        for event in &player.events {
            self.flow
                .apply_interaction(event.task_id, &event.prompt_key)?;
        }

        self.update_scamera_detection(player.camera.position, world)?;

        let (_outcome, transitions) = self.flow.advance(delta)?;
        self.handle_object_events()?;
        self.advance_ai(player.camera.position, delta, world)?;
        self.reconcile_guard_deaths()?;
        self.sync_ai_detection()?;
        self.effects.advance(delta);
        self.mount.advance(delta);

        Ok(GameplayFrame {
            player,
            flow: self.flow.hud(),
            transitions,
            effects: self.effects.descriptors(),
            living_ai: self.living_ai(),
        })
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
        self.player = PlayerController::new(self.spawn_position, self.spawn_yaw);
        self.effects = EffectRuntime::new();
        self.mount = StationaryGunMount::detached();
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

        let _seeded = seed_ai_scripts(&mut self.ai, &mut self.ai_scripts, &self.navigation);
    }

    /// Returns the player HUD snapshot.
    #[must_use]
    pub fn hud(&self) -> PlayerHud {
        self.player.hud()
    }

    /// Returns the last camera pose resolved by a controller step.
    #[must_use]
    pub fn camera_pose(&self) -> CameraPose {
        self.last_camera
    }

    /// Returns a fresh camera pose from current player state for frame rendering.
    #[must_use]
    pub fn camera_pose_with_world(&self, world: &CollisionWorld) -> CameraPose {
        self.player.camera_pose(world)
    }

    /// Pauses or resumes player simulation while preserving state.
    pub fn set_paused(&mut self, paused: bool) {
        self.player.set_paused(paused);
    }

    /// Applies mouse look deltas to the player camera.
    pub fn look(&mut self, yaw_delta: f64, pitch_delta: f64) {
        self.player.look(yaw_delta, pitch_delta);
    }

    /// Returns current flow outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.flow.outcome()
    }

    /// Returns current mission tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.flow.tick()
    }

    /// Returns the current relative mission path.
    #[must_use]
    pub fn mission_path(&self) -> &str {
        &self.mission_rel
    }

    /// Loads the manifest next mission when the current mission completed.
    pub fn advance_mission(&mut self) -> Result<Option<MissionFlowOutcome>, GameplayError> {
        let MissionFlowOutcome::Completed { next_mission_id } = self.flow.outcome() else {
            return Ok(None);
        };

        if next_mission_id < 0 {
            return Ok(None);
        }

        let Some(next_rel) = find_mission_path(&self.root, next_mission_id)? else {
            return Err(GameplayError::without_offset(
                crate::GameplayErrorKind::UnknownDefinition,
                &self.mission_rel,
                format!("manifest next mission id {next_mission_id} not found"),
            ));
        };
        let next_path = MissionPath::parse(&next_rel).map_err(|error| {
            GameplayError::without_offset(
                crate::GameplayErrorKind::InvalidValue,
                &next_rel,
                error.to_string(),
            )
        })?;
        let mission = load_mission(&self.root, &next_path)
            .map_err(|error| GameplayError::from_mission(&error))?;
        let (spawn_position, spawn_yaw) = mission_spawn(&mission);
        let setup = initialize_mission(
            &self.root,
            next_path.as_str(),
            &mission,
            spawn_position,
            spawn_yaw,
            &self.definitions,
            &self.difficulty,
        )?;

        self.mission = mission;
        self.flow = setup.flow;
        self.player = setup.player;
        self.navigation = setup.navigation;
        self.ai_templates = setup.ai.clone();
        self.ai = setup.ai;
        self.ai_scripts = setup.ai_scripts;
        self.guard_spawns.clear();
        self.effects = EffectRuntime::new();
        self.mount = StationaryGunMount::detached();
        self.spawn_position = spawn_position;
        self.spawn_yaw = spawn_yaw;
        self.last_camera = setup.last_camera;
        self.mission_rel = next_rel;

        Ok(Some(self.flow.outcome()))
    }
}
