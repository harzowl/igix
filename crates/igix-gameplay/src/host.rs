//! Integrated Bevy-free gameplay session combining flow, player, AI and effects.

use std::fs;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_formats_qvm::QvmFile;
use igix_mission::{MissionData, extract_manifest, load_mission};
use igix_qvm::{Interpreter, RecordingHost};
use igix_task::Scalar;

use crate::definitions::{GameplayDefinitions, load_gameplay_definitions};
use crate::error::GameplayError;
use crate::flow::{FlowHudState, MissionFlowOutcome, MissionFlowRuntime, MissionFlowTransition};
use crate::player::{
    CameraPose, CollisionBox, InteractionTarget, PlayerController, PlayerFrame, PlayerHud,
    PlayerInput, WorldVector,
};
use crate::systems::{
    AiAgent, AiAgentState, AiPerception, EffectDescriptor, EffectRuntime, StationaryGunMount,
};

/// Output of one integrated 30 Hz gameplay tick.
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
        let flow = MissionFlowRuntime::load(&mission)?;
        let player = PlayerController::new(spawn_position, spawn_yaw);
        let last_camera = PlayerController::new(spawn_position, spawn_yaw)
            .step(
                &PlayerInput::default(),
                &definitions.player.general,
                &[],
                &[],
            )
            .camera;
        let ai = mission_ai_agents(&mission, spawn_position, spawn_yaw);

        Ok(Self {
            definitions,
            mission,
            flow,
            player,
            ai,
            effects: EffectRuntime::new(),
            mount: StationaryGunMount::detached(),
            spawn_position,
            spawn_yaw,
            last_camera,
            root: root.clone(),
            mission_rel: mission_path.as_str().to_owned(),
        })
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

    /// Advances one deterministic 30 Hz gameplay tick.
    pub fn step(
        &mut self,
        input: &PlayerInput,
        targets: &[InteractionTarget],
        boxes: &[CollisionBox],
    ) -> Result<GameplayFrame, GameplayError> {
        let player = self
            .player
            .step(input, &self.definitions.player.general, targets, boxes);

        self.last_camera = player.camera;

        self.flow.set_symbol(
            "HumanPlayer.isDead",
            Scalar::Bool {
                value: player.hud.health <= 0.0,
            },
        );

        let (_outcome, transitions) = self.flow.step()?;

        for agent in &mut self.ai {
            agent.tick(self.flow.tick());
        }

        self.effects.step();
        self.mount.step();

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

    /// Restarts flow, player and effects from mission start.
    pub fn retry(&mut self) {
        self.flow.restart();
        self.player = PlayerController::new(self.spawn_position, self.spawn_yaw);
        self.effects = EffectRuntime::new();
        self.mount = StationaryGunMount::detached();
        self.ai = mission_ai_agents(&self.mission, self.spawn_position, self.spawn_yaw);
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
        let flow = MissionFlowRuntime::load(&mission)?;
        let (spawn_position, spawn_yaw) = mission_spawn(&mission);
        let last_camera = PlayerController::new(spawn_position, spawn_yaw)
            .step(
                &PlayerInput::default(),
                &self.definitions.player.general,
                &[],
                &[],
            )
            .camera;
        let ai = mission_ai_agents(&mission, spawn_position, spawn_yaw);

        self.mission = mission;
        self.flow = flow;
        self.player = PlayerController::new(spawn_position, spawn_yaw);
        self.ai = ai;
        self.effects = EffectRuntime::new();
        self.mount = StationaryGunMount::detached();
        self.spawn_position = spawn_position;
        self.spawn_yaw = spawn_yaw;
        self.last_camera = last_camera;
        self.mission_rel = next_rel;

        Ok(Some(self.flow.outcome()))
    }
}

/// Finds the mission directory whose `mission.qvm` declares one mission id.
fn find_mission_path(root: &DataRoot, target_id: i32) -> Result<Option<String>, GameplayError> {
    let missions = root.path().join("missions");

    for location in sorted_dirs(&missions) {
        let location_path = missions.join(&location);

        for level in sorted_dirs(&location_path) {
            let script_path = location_path.join(&level).join("mission.qvm");
            let Ok(bytes) = fs::read(&script_path) else {
                continue;
            };
            let Ok(file) = QvmFile::parse(&bytes) else {
                continue;
            };
            let mut host = RecordingHost::new();

            if Interpreter::new()
                .run("mission.qvm", &file, &mut host)
                .is_err()
            {
                continue;
            }

            if let Ok(manifest) = extract_manifest(host.calls())
                && manifest.mission_id == target_id
            {
                return Ok(Some(format!("{location}/{level}")));
            }
        }
    }

    Ok(None)
}

/// Lists directory names beneath one path in deterministic sorted order.
fn sorted_dirs(path: &std::path::Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .collect();

    names.sort();

    names
}

/// Derives render-local spawn position and yaw from the mission HumanPlayer.
fn mission_spawn(mission: &MissionData) -> (WorldVector, f64) {
    let Some(human) = mission.human_players.first() else {
        return (WorldVector::new(0.0, 0.0, 0.0), 0.0);
    };

    let _ = igix_core::RawPosition {
        x: f64::from(human.position.x),
        y: f64::from(human.position.y),
        z: f64::from(human.position.z),
    };
    let yaw = f64::from(human.gamma + std::f32::consts::PI).to_degrees();

    (WorldVector::new(0.0, 0.0, 0.0), yaw)
}

/// Builds AI agents from mission HumanAI placements and default perception.
fn mission_ai_agents(mission: &MissionData, spawn: WorldVector, spawn_yaw: f64) -> Vec<AiAgent> {
    let perception = AiPerception {
        cone_half_angle_degrees: 45.0,
        sight_range: 50.0,
        hearing_range: 20.0,
        aim_tolerance_degrees: 15.0,
    };

    mission
        .human_ai
        .iter()
        .enumerate()
        .map(|(index, _record)| {
            let offset = index as f64 * 1.5;

            AiAgent::new(
                index as i32 + 1,
                2,
                WorldVector::new(spawn.x + offset, spawn.y, spawn.z + 4.0),
                spawn_yaw,
                perception,
            )
        })
        .collect()
}
