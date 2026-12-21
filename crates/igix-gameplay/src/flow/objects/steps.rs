//! Expression-driven object task-state updates.

use igix_mission::TaskType;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    runtime::MissionFlowRuntime, state::ticks_from_seconds, types::MissionObjectEvent,
};

impl MissionFlowRuntime {
    /// Evaluates and publishes one object task's expression-driven state.
    pub(in crate::flow) fn step_object_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        match self.tasks[index].task_type {
            Some(TaskType::AnimTask) => self.step_anim_task(index, delta_seconds),
            Some(TaskType::ConditionalSound) => self.step_conditional_sound(index),
            Some(TaskType::AiStationaryGunHolder) => {
                self.step_visibility(index, "On expression", "isOn");
            }
            Some(TaskType::BinocularOverlayHolder) => {
                self.step_visibility(index, "Visible expression", "isVisible");
            }
            Some(TaskType::Door) => self.step_door(index, delta_seconds)?,
            Some(TaskType::Switch) => self.step_switch(index),
            Some(TaskType::Terminal) => self.step_terminal(index, delta_seconds)?,
            Some(TaskType::GenericTba | TaskType::PlaceExplosiveTba) => {
                self.step_generic_tba(index, delta_seconds)?;
            }
            Some(TaskType::AlarmControl) => {
                self.update_explosion(index, delta_seconds)?;
                self.step_alarm_control(index);
            }
            Some(TaskType::SecurityCamera) => self.step_scamera(index, delta_seconds)?,
            Some(TaskType::Elevator) => self.step_elevator(index),
            Some(TaskType::SecurityCameraControl) => {
                self.update_explosion(index, delta_seconds)?;
                self.step_scamera_control(index);
            }
            Some(TaskType::ExplodeObject) => self.update_explosion(index, delta_seconds)?,
            Some(TaskType::Generator | TaskType::Radio | TaskType::Siren) => {
                self.step_on_off_object(index, delta_seconds)?;
            }
            Some(TaskType::Smoke) => self.step_smoke(index, self.tick)?,
            Some(TaskType::RainEffect) => self.step_rain(index, delta_seconds),
            Some(TaskType::MineField) => self.step_mine_field(index, delta_seconds)?,
            Some(TaskType::GuardGenerator) => self.step_guard_generator(index)?,
            _ => {}
        }

        Ok(())
    }

    /// Advances one `Door` lock, open/close request and interpolation state.
    fn step_door(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let picked = self.task_flag(index, "isPicked");

        if let Some(locked) = self.expression_truthy(index, "Locked expression") {
            self.tasks[index].set_flag("isLocked", locked && !picked);
        }

        if picked {
            self.tasks[index].set_flag("isLocked", false);
        }

        let was_open = self.task_flag(index, "isOpen");
        let was_closed = self.task_flag(index, "isClosed");
        let mut requested = self.tasks[index].object.door_open_requested;

        if was_closed && self.expression_truthy(index, "Open door expression") == Some(true) {
            requested = true;
        }

        if was_open && self.expression_truthy(index, "Close door expression") == Some(true) {
            requested = false;
        }

        let duration = self.tasks[index]
            .reals
            .get("Open time")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.tasks[index].script_name,
                    "Door task is missing its Open time field",
                )
            })?;
        let duration_ticks = (duration * 30.0).max(1.0);
        let delta_ticks = (delta_seconds * 30.0).max(0.0);
        let step = (delta_ticks / duration_ticks) as f32;
        let progress = self.tasks[index].object.door_progress;
        let progress = if requested {
            (progress + step).min(1.0)
        } else {
            (progress - step).max(0.0)
        };
        let is_open = requested && progress >= 1.0 - 1.0e-4;
        let is_closed = !requested && progress <= 1.0e-4;

        self.tasks[index].set_flag("isLastOpen", was_open);
        self.tasks[index].set_flag("isLastClosed", was_closed);
        self.tasks[index].set_flag("isOpen", is_open);
        self.tasks[index].set_flag("isClosed", is_closed);

        let open_ticks = if is_open {
            self.tasks[index]
                .integers
                .get("nDoorOpenTicks")
                .copied()
                .unwrap_or(0)
                + ticks_from_seconds(delta_seconds) as i64
        } else {
            0
        };

        self.tasks[index].set_integer("nDoorOpenTicks", open_ticks);
        self.tasks[index].object.door_open_requested = requested;
        self.tasks[index].object.door_progress = progress;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances one `Switch` expression and two-tick press pulse timing.
    fn step_switch(&mut self, index: usize) {
        let was_on = self.task_flag(index, "isOn");

        if let Some(on) = self.expression_truthy(index, "On") {
            self.tasks[index].set_flag("isLastOn", was_on);
            self.tasks[index].set_flag("isOn", on);
        }

        if let Some(pressed_at) = self.tasks[index].object.switch_pressed_at
            && self.tick > pressed_at + 2
        {
            let pressed = self.task_flag(index, "isPressed");

            self.tasks[index].set_flag("isLastPressed", pressed);
            self.tasks[index].set_flag("isPressed", false);
        }

        self.sync_task_symbols(index);
    }

    /// Advances one `Terminal` power, explosion and hack pulse state.
    fn step_terminal(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let started = self.tasks[index].object.terminal_hacked_at;

        self.step_powered_tba(index, delta_seconds, "isHackedThisTick", started)
    }

    /// Advances one generic TBA activation and completion pulse state.
    fn step_generic_tba(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let started = self.tasks[index].object.tba_finished_at;

        self.step_powered_tba(index, delta_seconds, "isFinishedThisTick", started)
    }

    /// Advances shared TBA power, pulse and timed-flag state.
    fn step_powered_tba(
        &mut self,
        index: usize,
        delta_seconds: f64,
        flag: &str,
        started: Option<u64>,
    ) -> Result<(), GameplayError> {
        self.update_powered_object(index, delta_seconds, "On Expression")?;
        self.update_tba_in_use_pulse(index);
        self.clear_timed_flag(index, flag, started);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Evaluates a named object power expression and explosion state.
    fn update_powered_object(
        &mut self,
        index: usize,
        delta_seconds: f64,
        expression: &str,
    ) -> Result<(), GameplayError> {
        self.update_explosion(index, delta_seconds)?;

        if self.task_flag(index, "isExploded") {
            self.tasks[index].set_flag("isOn", false);
        } else if let Some(on) = self.expression_truthy(index, expression) {
            self.tasks[index].set_flag("isOn", on);
        }

        Ok(())
    }

    /// Advances the shared two-tick TBA in-use and last-in-use flags.
    fn update_tba_in_use_pulse(&mut self, index: usize) {
        if let Some(used_at) = self.tasks[index].object.tba_in_use_at
            && self.tick > used_at + 2
        {
            self.tasks[index].set_flag("isInUse", false);
        }

        let in_use = self.task_flag(index, "isInUse");

        self.tasks[index].set_flag("isLastInUse", in_use);
    }

    /// Clears one pulse flag after its originating tick ages past two ticks.
    fn clear_timed_flag(&mut self, index: usize, field: &str, started_at: Option<u64>) {
        if let Some(tick) = started_at
            && self.tick > tick + 2
        {
            self.tasks[index].set_flag(field, false);
        }
    }

    /// Evaluates alarm-control trigger/alarm expressions under its enable flag.
    fn step_alarm_control(&mut self, index: usize) {
        let enabled = !self.task_flag(index, "isExploded")
            && self
                .expression_truthy(index, "On Expression")
                .unwrap_or(true);

        if !enabled {
            self.tasks[index].set_flag("isTrigger", false);
            self.tasks[index].set_flag("isAlarm", false);
        } else {
            let trigger = self
                .expression_truthy(index, "Trigger Expression")
                .unwrap_or(false);
            let alarm = self
                .expression_truthy(index, "Alarm Expression")
                .unwrap_or(false);

            self.tasks[index].set_flag("isTrigger", trigger);
            self.tasks[index].set_flag("isAlarm", alarm);

            if trigger {
                self.tasks[index].set_integer("nTriggerLastTick", self.tick as i64);
            }
        }

        let alarm = self.task_flag(index, "isAlarm");
        let previous = self.tasks[index].object.alarm_active;

        if alarm != previous {
            let task_id = self.tasks[index].task_id;

            self.tasks[index].object.alarm_active = alarm;
            self.object_events.push(MissionObjectEvent::AlarmChanged {
                task_id,
                active: alarm,
            });
        }

        self.sync_task_symbols(index);
    }

    /// Advances camera-control enable, detection expression and explosion state.
    fn step_scamera_control(&mut self, index: usize) {
        if self.task_flag(index, "isExploded") {
            self.tasks[index].set_flag("isOn", false);
            self.tasks[index].set_flag("isDetection", false);
        } else {
            if let Some(on) = self.expression_truthy(index, "On Expression") {
                self.tasks[index].set_flag("isOn", on);
            }

            let detection = self
                .expression_truthy(index, "Detection Expression")
                .unwrap_or(false);

            self.tasks[index].set_flag("isDetection", detection);
        }

        self.sync_task_symbols(index);
    }

    /// Advances generator, radio or siren power expressions and explosion state.
    fn step_on_off_object(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let expression = if self.tasks[index].task_type == Some(TaskType::Siren) {
            "On Expression"
        } else {
            "On expression"
        };

        self.update_powered_object(index, delta_seconds, expression)?;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Applies scripted explosion expression and delay to one object task.
    fn update_explosion(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        if self.task_flag(index, "isExploded") {
            return Ok(());
        }

        let triggered = self
            .expression_truthy(index, "Explosion expression")
            .unwrap_or(false);

        if !triggered {
            return Ok(());
        }

        let delay = self.tasks[index]
            .reals
            .get("Explosion delay")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.tasks[index].script_name,
                    "Explodable task is missing its Explosion delay field",
                )
            })?;
        let delay_ticks = (delay * 30.0).round() as i64;

        if delay_ticks <= 0 {
            self.mark_exploded(index);

            return Ok(());
        }

        let remaining = self.tasks[index]
            .object
            .explosion_countdown
            .unwrap_or(delay_ticks);
        let remaining = remaining - ticks_from_seconds(delta_seconds) as i64;

        if remaining <= 0 {
            self.mark_exploded(index);
        } else {
            self.tasks[index].object.explosion_countdown = Some(remaining);
        }

        Ok(())
    }

    /// Marks one explodable task detonated and emits its object/effect events once.
    fn mark_exploded(&mut self, index: usize) {
        let task_id = self.tasks[index].task_id;
        let position = self
            .task_position_local(task_id)
            .or(self.tasks[index].object.authored_position)
            .unwrap_or(crate::player::WorldVector::ZERO);
        let spec = self.tasks[index].object.explosion_spec.clone();

        self.tasks[index].set_flag("isExploded", true);
        self.tasks[index].object.explosion_countdown = None;
        self.object_events
            .push(MissionObjectEvent::ExplodeObjectExploded { task_id });

        if let Some(spec) = spec {
            self.effect_events
                .push(crate::flow::types::MissionEffectEvent::ObjectExplosion {
                    task_id,
                    position,
                    spec,
                    snap_to_ground: false,
                    explode_close_to_task_id: None,
                });
        }
    }

    /// Evaluates one loaded visibility expression into a task boolean flag.
    fn step_visibility(&mut self, index: usize, expression: &str, flag: &str) {
        let visible = self.expression_truthy(index, expression).unwrap_or(false);

        self.tasks[index].set_flag(flag, visible);
        self.sync_task_symbols(index);
    }

    /// Returns a previously evaluated boolean expression value for one task.
    pub(in crate::flow) fn expression_truthy(&self, index: usize, name: &str) -> Option<bool> {
        if let Some(value) = self.tasks[index].flags.get(name) {
            return Some(*value);
        }

        self.tasks[index]
            .integers
            .get(name)
            .map(|value| *value != 0)
    }
}
