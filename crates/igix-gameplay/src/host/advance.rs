//! Frame advance phases with coarse trace spans for profiling.

use crate::error::GameplayError;
use crate::player::{CollisionWorld, InteractionTarget, PlayerInput};

use super::{GameplayFrame, GameplaySession};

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
        let active_input = if self.flow.player_input_enabled() {
            input
        } else {
            &disabled_input
        };
        let player = tracing::trace_span!("player_step").in_scope(|| {
            self.player.step_delta(
                active_input,
                &self.definitions.player.general,
                &self.definitions.locomotion,
                targets,
                world,
                delta,
            )
        });

        self.last_camera = player.camera;
        tracing::trace_span!("player_pickups").in_scope(|| self.collect_pickups())?;

        tracing::trace_span!("player_weapons").in_scope(|| {
            if !self.flow.player_input_enabled() || player.hud.health <= 0.0 {
                self.advance_player_weapon(&PlayerInput::default(), world)
            } else {
                self.advance_player_weapon(active_input, world)
            }
        })?;
        tracing::trace_span!("player_grenades")
            .in_scope(|| self.advance_player_grenades(delta, world))?;
        tracing::trace_span!("player_devices")
            .in_scope(|| self.advance_player_devices(delta, world))?;

        let player_dead = self.player.health() <= 0.0;

        for record in &self.mission.human_players {
            self.flow
                .set_task_flag("HumanPlayer", record.header.task_id, "isDead", player_dead)?;
        }

        for event in &player.events {
            self.flow
                .apply_interaction(event.task_id, &event.prompt_key)?;
        }

        tracing::trace_span!("scamera_detection")
            .in_scope(|| self.update_scamera_detection(player.camera.position, world))?;
        self.publish_area_occupants();

        let (_outcome, transitions) =
            tracing::trace_span!("flow_advance").in_scope(|| self.flow.advance(delta))?;
        tracing::trace_span!("object_events").in_scope(|| self.handle_object_events())?;
        tracing::trace_span!("ai_advance")
            .in_scope(|| self.advance_ai(player.camera.position, delta, world))?;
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
}
