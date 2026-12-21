//! Manifest next-mission chaining for the integrated gameplay session.

use igix_core::MissionPath;
use igix_mission::MissionData;

use super::GameplaySession;
use super::pickups;
use super::player_combat::PlayerCombat;
use super::setup::{MissionSetup, MissionSpawn, find_mission_path};
use crate::definitions::load_mission_sound_definitions;
use crate::error::GameplayError;
use crate::flow::MissionFlowOutcome;

impl GameplaySession {
    /// Clears round-scoped combat state and reinitializes player weapon data.
    pub(super) fn reset_transient_runtime(&mut self) {
        self.effects = crate::systems::EffectRuntime::new();
        self.mount = crate::systems::StationaryGunMount::detached();
        self.player_combat = self.player_combat_template.clone();
        self.player_grenades.clear();
        self.player_mines.clear();
        self.player_missiles.clear();
        self.pending_sound_requests.clear();
        self.next_transient_sound_id = 1;
        self.footstep_counter = 0;

        for pickup in &mut self.pickups {
            pickup.collected = false;
        }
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
        let mission = MissionData::builder()
            .root(&self.root)
            .mission(&next_path)
            .build()
            .map_err(|error| GameplayError::from_mission(&error))?;
        let player_combat = PlayerCombat::from_definitions(&self.definitions, &mission)?;
        let pickups = pickups::PickupState::build_all(&mission, &self.definitions)?;
        let mission_sounds =
            load_mission_sound_definitions(&self.root, &mission.manifest.level_resource_path)?;
        let spawn = MissionSpawn::from_mission(&mission);
        let spawn_position = spawn.position;
        let spawn_yaw = spawn.yaw;
        let setup = MissionSetup::initialize(
            &self.root,
            next_path.as_str(),
            &mission,
            spawn_position,
            spawn_yaw,
            &self.definitions,
            &self.difficulty,
        )?;

        self.mission = mission;
        self.player_combat_template = player_combat;
        self.pickups = pickups;
        self.ai_task_targets = setup.ai_task_targets;
        self.flow = setup.flow;
        self.player = setup.player;
        self.navigation = setup.navigation;
        self.ai_templates = setup.ai.clone();
        self.ai = setup.ai;
        self.ai_scripts = setup.ai_scripts;
        self.guard_spawns.clear();
        self.last_cutscene_deletions = 0;
        self.reset_transient_runtime();
        self.spawn_position = spawn_position;
        self.spawn_yaw = spawn_yaw;
        self.last_camera = setup.last_camera;
        self.mission_rel = next_rel;
        self.mission_sounds = mission_sounds;
        self.sound_bank
            .rebind(&self.mission.manifest.level_resource_path)?;

        Ok(Some(self.flow.outcome()))
    }
}
