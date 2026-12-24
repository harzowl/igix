//! Frame advance phases with coarse trace spans for profiling.

use crate::error::GameplayError;
use crate::player::{CollisionWorld, InteractionTarget, PlayerInput};

use super::{GameplayFrame, GameplaySession};

/// Fixed combat logic rate in hertz, matching recovered engine task updates.
const COMBAT_TICKS_PER_SECOND: f64 = 30.0;

/// Tolerance guarding whole 30 Hz combat ticks against floating-point drift.
const COMBAT_TICK_EPSILON: f64 = 1.0e-6;

impl GameplaySession {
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
        let _span = tracing::trace_span!("gameplay_advance").entered();
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };
        let disabled_input = PlayerInput::default();
        let cutscene_active = self.session_flow.flow.cutscene_active();
        let accepting_input = self.session_flow.flow.player_input_enabled() && !cutscene_active;
        let mut effective_input = if accepting_input {
            *input
        } else {
            disabled_input
        };

        if accepting_input {
            let root = self.session_runtime.root.clone();

            if let Some(journal) = &mut self.session_runtime.input_journal {
                effective_input = journal.prepare_input(&root, effective_input)?;
            }
        }

        let active_input = &effective_input;

        let pending_ticks = self
            .state
            .dynamic_state
            .runtime_trackers
            .combat_tick_remainder
            + delta * COMBAT_TICKS_PER_SECOND;
        let combat_ticks = (pending_ticks + COMBAT_TICK_EPSILON).floor().max(0.0) as u32;

        self.state
            .dynamic_state
            .runtime_trackers
            .combat_tick_remainder = (pending_ticks - f64::from(combat_ticks)).max(0.0);

        self.handle_stationary_gun_interaction(active_input, accepting_input)?;
        self.refresh_stationary_gun_view();

        let other_humans = self
            .state
            .dynamic_state
            .ai
            .iter()
            .filter(|agent| agent.state != crate::systems::AiAgentState::Dead)
            .map(|agent| agent.position)
            .collect();

        self.session_player.player.set_other_humans(other_humans);

        let mut player = tracing::trace_span!("player_step").in_scope(|| {
            if cutscene_active {
                self.session_player.player.cutscene_hold_frame(world)
            } else {
                self.session_player.player.step_delta(
                    active_input,
                    &self.session_definitions.definitions.player.general,
                    &self.session_definitions.definitions.locomotion,
                    targets,
                    world,
                    delta,
                )
            }
        });

        let motion_events = player.motion_events.clone();

        self.session_camera.last_camera = player.camera;
        tracing::trace_span!("player_pickups").in_scope(|| self.collect_pickups())?;

        tracing::trace_span!("player_weapons").in_scope(|| -> Result<(), GameplayError> {
            for _ in 0..combat_ticks {
                if self.session_mount.mount.mounted() {
                    self.advance_stationary_gun_weapon(active_input, world)?;
                } else if !accepting_input || player.hud.health <= 0.0 {
                    self.advance_player_weapon(&PlayerInput::default(), world)?;
                } else {
                    self.advance_player_weapon(active_input, world)?;
                }
            }

            Ok(())
        })?;
        self.session_runtime
            .player_combat
            .advance_weapon_switch_frame(delta);
        player.camera = self.session_camera.last_camera;
        tracing::trace_span!("player_grenades")
            .in_scope(|| self.advance_player_grenades(delta, world))?;
        tracing::trace_span!("player_devices")
            .in_scope(|| self.advance_player_devices(delta, world))?;
        tracing::trace_span!("player_casings").in_scope(|| self.advance_player_casings(delta));

        let player_dead = self.session_player.player.health() <= 0.0;

        for record in &self.session_mission.mission.world_state.human_players {
            self.session_flow.flow.set_task_flag(
                "HumanPlayer",
                record.header.task_id,
                "isDead",
                player_dead,
            )?;
        }

        for event in &player.events {
            self.session_flow
                .flow
                .apply_interaction(event.task_id, &event.prompt_key)?;
        }

        tracing::trace_span!("scamera_detection")
            .in_scope(|| self.update_scamera_detection(player.camera.position, world))?;
        self.publish_area_occupants();
        self.sync_flow_task_positions(player.camera.position);

        self.session_flow
            .flow
            .sync_status_message_text_lengths(&self.session_runtime.messages);

        let step = tracing::trace_span!("flow_advance")
            .in_scope(|| self.session_flow.flow.advance(delta))?;
        let transitions = step.transitions;

        if self.advance_fence_hazards()? {
            player.hud = self.session_player.player.hud();
        }

        self.apply_cutscene_deletion_cleanup();
        self.handle_player_motion_events(&motion_events);
        self.handle_effect_events(world);
        tracing::trace_span!("object_events").in_scope(|| self.handle_object_events())?;
        tracing::trace_span!("ai_advance")
            .in_scope(|| self.advance_ai(player.camera.position, delta, combat_ticks, world))?;
        self.reconcile_guard_deaths()?;
        self.sync_ai_detection()?;
        self.session_effects.effects.advance(delta);

        Ok(GameplayFrame {
            player,
            flow: self.session_flow.flow.hud(),
            transitions,
            effects: self.session_effects.effects.descriptors(),
            living_ai: self.living_ai(),
            combat_ticks,
        })
    }

    /// Clears transient cutscene effects when scripts request `Game_CutsceneDelete`.
    fn apply_cutscene_deletion_cleanup(&mut self) {
        let deletions = self.session_flow.flow.cutscene_deletions();

        if deletions
            != self
                .state
                .dynamic_state
                .runtime_trackers
                .last_cutscene_deletions
        {
            self.state
                .dynamic_state
                .runtime_trackers
                .last_cutscene_deletions = deletions;
            self.session_effects.effects = crate::systems::EffectRuntime::new();
            self.session_effects.casings.clear();
            self.session_effects.casing_tick_remainder = 0.0;
        }
    }

    /// Publishes current actor task positions for cutscene target and link references.
    fn sync_flow_task_positions(&mut self, player_position: crate::player::WorldVector) {
        for record in &self.session_mission.mission.world_state.human_players {
            self.session_flow
                .flow
                .set_task_position(record.header.task_id, player_position);
        }

        if self.session_flow.flow.cutscene_active() {
            return;
        }

        let mut updates = Vec::new();

        for agent in &self.state.dynamic_state.ai {
            if agent.target.soldier_task_id >= 0 {
                updates.push((agent.target.soldier_task_id, agent.position));
            }

            if agent.core.ai_task_id >= 0 {
                updates.push((agent.core.ai_task_id, agent.position));
            }
        }

        for (task_id, position) in updates {
            self.session_flow.flow.set_task_position(task_id, position);
        }
    }
}
