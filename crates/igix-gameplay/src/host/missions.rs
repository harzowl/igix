//! Manifest next-mission chaining for the integrated gameplay session.

use igix_core::MissionPath;
use igix_mission::MissionData;

use super::GameplaySession;
use super::pickups;
use super::player_combat::PlayerCombat;
use super::setup::{MissionSetup, MissionSpawn};
use crate::definitions::load_mission_sound_definitions;
use crate::error::GameplayError;
use crate::flow::MissionFlowOutcome;

impl GameplaySession {
    /// Clears round-scoped combat state and reinitializes player weapon data.
    pub(super) fn reset_transient_runtime(&mut self) {
        self.session_effects.effects = crate::systems::EffectRuntime::new();
        self.reset_stationary_guns();

        if let Some(journal) = &mut self.session_runtime.input_journal {
            journal.reset();
        }

        self.session_runtime.player_combat = self.session_runtime.player_combat_template.clone();
        self.state.dynamic_state.breakables.broken_objects.clear();
        self.state.dynamic_state.breakables.health.clear();
        self.state.dynamic_state.player_grenades.clear();
        self.state.dynamic_state.player_mines.clear();
        self.state.dynamic_state.player_missiles.clear();
        self.session_effects.casings.clear();
        self.session_effects.casing_tick_remainder = 0.0;
        self.session_effects.pending_explosion_events.clear();
        self.state.sound_state.pending_sound_requests.clear();
        self.state.sound_state.next_transient_sound_id = 1;
        self.state.sound_state.footstep_counter = 0;
        self.state.sound_state.player_fire_loop = None;
        self.state.sound_state.next_fire_loop_generation = 1;
        self.state
            .dynamic_state
            .runtime_trackers
            .last_cutscene_deletions = 0;
        self.state.dynamic_state.runtime_trackers.last_ai_idle_tick = 0;
        self.state
            .dynamic_state
            .runtime_trackers
            .combat_tick_remainder = 0.0;
        self.session_runtime.combat_random = crate::random::PseudoRandomState::seeded(0);

        for pickup in &mut self.state.dynamic_state.pickups {
            pickup.collected = false;
        }
    }

    /// Loads the manifest next mission when the current mission completed.
    pub fn advance_mission(&mut self) -> Result<Option<MissionFlowOutcome>, GameplayError> {
        let MissionFlowOutcome::Completed { next_mission_id } = self.session_flow.flow.outcome()
        else {
            return Ok(None);
        };

        if next_mission_id < 0 {
            return Ok(None);
        }

        let Some(next_rel) = self
            .session_runtime
            .profile
            .active_profile
            .mission_path_for_id(&self.session_runtime.root, next_mission_id)?
        else {
            return Err(GameplayError::without_offset(
                crate::GameplayErrorKind::UnknownDefinition,
                &self.state.dynamic_state.mission_context.rel,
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
            .root(&self.session_runtime.root)
            .mission(&next_path)
            .build()
            .map_err(|error| GameplayError::from_mission(&error))?;
        let mut player_combat =
            PlayerCombat::from_definitions(&self.session_definitions.definitions, &mission)?;
        player_combat.copy_clip_durations_from(&self.session_runtime.player_combat_template);

        let pickups =
            pickups::PickupState::build_all(&mission, &self.session_definitions.definitions)?;
        let stationary_guns = super::stationary_gun::StationaryGunSite::build_all(
            &mission,
            &self.session_definitions.definitions,
        )?;
        let mission_sounds = load_mission_sound_definitions(
            &self.session_runtime.root,
            &mission.world_state.manifest.level_resource_path,
        )?;
        let spawn = MissionSpawn::from_mission(&mission);
        let spawn_position = spawn.position;
        let spawn_yaw = spawn.yaw;
        let setup = MissionSetup::initialize(
            &self.session_runtime.root,
            next_path.as_str(),
            &mission,
            spawn_position,
            spawn_yaw,
            &self.session_definitions.definitions,
            &self.state.dynamic_state.mission_context.difficulty,
        )?;

        self.session_mission.mission = mission;
        self.session_runtime.player_combat_template = player_combat;
        self.state.dynamic_state.pickups = pickups;
        self.session_mount.sites = stationary_guns;
        self.session_runtime.ai_task_targets = setup.ai_task_targets;
        self.session_runtime.input_journal = setup.input_journal;
        self.session_flow.flow = setup.flow;
        self.apply_profile_options();
        self.session_player.player = setup.player;
        self.session_navigation.navigation = setup.navigation;
        self.state.dynamic_state.ai_templates = setup.ai.clone();
        self.state.dynamic_state.ai = setup.ai;
        self.session_ai_scripts.ai_scripts = setup.ai_scripts;
        self.state.dynamic_state.guard_spawns.clear();
        self.reset_transient_runtime();
        self.state.dynamic_state.runtime_trackers.mission_revision = self
            .state
            .dynamic_state
            .runtime_trackers
            .mission_revision
            .wrapping_add(1);
        self.session_spawn.spawn_position = spawn_position;
        self.state.dynamic_state.spawn_yaw = spawn_yaw;
        self.session_camera.last_camera = setup.last_camera;
        self.state.dynamic_state.mission_context.rel = next_rel;
        self.state.dynamic_state.mission_context.sounds = mission_sounds;
        self.session_runtime.sound_bank.rebind(
            &self
                .session_mission
                .mission
                .world_state
                .manifest
                .level_resource_path,
        )?;

        Ok(Some(self.session_flow.flow.outcome()))
    }
}
