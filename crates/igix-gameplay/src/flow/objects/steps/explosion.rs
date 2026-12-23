//! Explodable task expression, delay and event handling.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    runtime::MissionFlowRuntime, state::ticks_from_seconds, types::MissionObjectEvent,
};

impl MissionFlowRuntime {
    /// Applies scripted explosion expression and delay to one object task.
    pub(super) fn update_explosion(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        if self.task_flag(index, "isExploded") {
            return Ok(());
        }

        let triggered = self
            .expression_truthy(index, "Explosion expression")
            .unwrap_or(false);

        if !triggered {
            return Ok(());
        }

        let delay = self.execution.tasks[index]
            .task_state
            .reals
            .get("Explosion delay")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.execution.tasks[index].task_state.script_name,
                    "Explodable task is missing its Explosion delay field",
                )
            })?;
        let delay_ticks = (delay * 30.0).round() as i64;

        if delay_ticks <= 0 {
            self.mark_exploded(index);

            return Ok(());
        }

        let remaining = self.execution.tasks[index]
            .object
            .object_explosion
            .explosion_countdown
            .unwrap_or(delay_ticks);
        let remaining = remaining - ticks_from_seconds(delta_seconds) as i64;

        if remaining <= 0 {
            self.mark_exploded(index);
        } else {
            self.execution.tasks[index]
                .object
                .object_explosion
                .explosion_countdown = Some(remaining);
        }

        Ok(())
    }

    /// Marks one explodable task detonated and emits its object/effect events once.
    pub(super) fn mark_exploded(&mut self, index: usize) {
        let task_id = self.execution.tasks[index].task_state.task_id;
        let raw_task_index = self.execution.tasks[index].task_state.raw_task_index;
        let authored_position = self.execution.tasks[index]
            .object
            .object_core
            .authored_position;
        let position = authored_position
            .and_then(|position| self.attached_task_world_position(raw_task_index, position))
            .or_else(|| self.task_position_local(task_id))
            .or(authored_position)
            .unwrap_or(crate::player::WorldVector::ZERO);
        let spec = self.execution.tasks[index]
            .object
            .object_explosion
            .explosion_spec
            .clone();

        self.execution.tasks[index].set_flag("isExploded", true);
        self.execution.tasks[index]
            .object
            .object_explosion
            .explosion_countdown = None;
        self.execution
            .object_events
            .push(MissionObjectEvent::ExplodeObjectExploded { task_id });

        if let Some(spec) = spec {
            self.execution.effect_events.push(
                crate::flow::types::MissionEffectEvent::ObjectExplosion {
                    task_id,
                    snap_to_ground: false,
                    explode_close_to_task_id: None,
                    position,
                    spec,
                },
            );
        }
    }
}
