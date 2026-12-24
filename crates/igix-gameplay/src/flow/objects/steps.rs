//! Expression-driven object task-state updates.

use igix_mission::TaskType;

use crate::coords::RawPositionExt;
use crate::player::WorldVector;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{
    runtime::MissionFlowRuntime, state::ticks_from_seconds, types::MissionObjectEvent,
};

use super::ObjectBehavior;

mod explosion;

impl MissionFlowRuntime {
    /// Evaluates and publishes one object task's expression-driven state.
    pub(in crate::flow) fn step_object_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        if matches!(
            self.execution.tasks[index].task_state.task_type,
            Some(TaskType::Terminal | TaskType::AlarmControl | TaskType::SecurityCameraControl)
        ) {
            self.advance_terminal_hack(index, delta_seconds);
        }

        match self.execution.tasks[index].task_state.task_type {
            Some(TaskType::AnimTask) => self.step_anim_task(index, delta_seconds),
            Some(TaskType::ConditionalSound) => self.step_conditional_sound(index),
            Some(TaskType::AiStationaryGunHolder) => {
                self.step_ai_gun_holder(index);
            }
            Some(TaskType::BinocularOverlayHolder) => {
                self.step_visibility(index, "Visible expression", "isVisible");
            }
            Some(TaskType::Door) => self.step_door(index, delta_seconds)?,
            Some(TaskType::Switch) => self.step_switch(index),
            Some(TaskType::Cabinet) => self.step_cabinet(index, delta_seconds),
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
            Some(TaskType::Generator) => self.step_generator(index, delta_seconds)?,
            Some(TaskType::Radio) => self.step_radio(index, delta_seconds)?,
            Some(TaskType::Siren) => self.step_siren(index, delta_seconds)?,
            Some(TaskType::AlarmLight) => self.step_alarm_light(index),
            Some(TaskType::RotatingObject) => self.step_rotating_object(index, delta_seconds),
            Some(TaskType::Train) => self.step_train(index),
            Some(TaskType::Car | TaskType::Heli | TaskType::Plane) => {
                self.step_vehicle(index);
            }
            Some(TaskType::Smoke) => self.step_smoke(index, self.execution.tick, delta_seconds)?,
            Some(TaskType::RainEffect) => self.step_rain(index, delta_seconds),
            Some(TaskType::MineField) => self.step_mine_field(index, delta_seconds)?,
            Some(TaskType::Fence) => self.step_fence(index),
            Some(TaskType::ComputerHilight) => self.step_computer_hilight(index),
            Some(TaskType::HumanPlayerInput) => self.step_human_player_input(index),
            Some(TaskType::AmbientArea) => self.step_ambient_area(index, delta_seconds),
            Some(TaskType::GuardGenerator) => self.step_guard_generator(index)?,
            _ => {}
        }

        Ok(())
    }

    /// Advances one `Door` lock, open/close request and interpolation state.
    fn step_door(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        if consume_remaining_ticks(
            &mut self.execution.tasks[index]
                .object
                .object_door
                .pick_remaining_ticks,
            delta_seconds,
        ) {
            self.complete_door_pick(index);
        }

        let picked = self.task_flag(index, "isPicked");

        if let Some(locked) = self.expression_truthy(index, "Locked expression") {
            self.execution.tasks[index].set_flag("isLocked", locked && !picked);
        }

        if picked {
            self.execution.tasks[index].set_flag("isLocked", false);
        }

        let was_open = self.task_flag(index, "isOpen");
        let was_closed = self.task_flag(index, "isClosed");
        let progress_before = self.execution.tasks[index].object.object_door.door_progress;
        let mut requested = self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested;

        if was_closed && self.expression_truthy(index, "Open door expression") == Some(true) {
            requested = true;
        }

        if was_open && self.expression_truthy(index, "Close door expression") == Some(true) {
            requested = false;
        }

        let duration = self.execution.tasks[index]
            .task_state
            .reals
            .get("Open time")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.execution.tasks[index].task_state.script_name,
                    "Door task is missing its Open time field",
                )
            })?;
        let duration_ticks = (duration * 30.0).max(1.0);
        let delta_ticks = (delta_seconds * 30.0).max(0.0);
        let step = (delta_ticks / duration_ticks) as f32;
        let progress = if requested {
            (progress_before + step).min(1.0)
        } else {
            (progress_before - step).max(0.0)
        };
        let is_open = requested && progress >= 1.0 - 1.0e-4;
        let is_closed = !requested && progress <= 1.0e-4;

        self.execution.tasks[index].set_flag("isLastOpen", was_open);
        self.execution.tasks[index].set_flag("isLastClosed", was_closed);
        self.execution.tasks[index].set_flag("isOpen", is_open);
        self.execution.tasks[index].set_flag("isClosed", is_closed);

        let open_ticks = if is_open {
            self.execution.tasks[index]
                .task_state
                .integers
                .get("nDoorOpenTicks")
                .copied()
                .unwrap_or(0)
                + ticks_from_seconds(delta_seconds) as i64
        } else {
            0
        };

        self.execution.tasks[index].set_integer("nDoorOpenTicks", open_ticks);
        self.execution.tasks[index]
            .object
            .object_door
            .door_open_requested = requested;
        self.execution.tasks[index].object.object_door.door_progress = progress;
        self.queue_door_sounds(index, was_closed, was_open, is_open, is_closed);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Applies recovered door open/close edge cues and the moving sound loop.
    fn queue_door_sounds(
        &mut self,
        index: usize,
        was_closed: bool,
        was_open: bool,
        is_open: bool,
        is_closed: bool,
    ) {
        if is_closed && !was_closed {
            self.queue_object_sound(index, "Close sound");
        }

        if is_open && !was_open {
            self.queue_object_sound(index, "Open sound");
        }

        let moving = !is_open && !is_closed;
        self.set_loop_for_power(index, moving, "Move sound");
    }

    /// Emits one authored object sound field at the task's resolved position.
    pub(in crate::flow) fn queue_object_sound(&mut self, index: usize, field: &str) {
        if !self.task_container_enabled(index) {
            return;
        }

        let Some(sound_name) = self.execution.tasks[index]
            .task_state
            .texts
            .get(field)
            .map(|sound| sound.trim().to_owned())
            .filter(|sound| !sound.is_empty())
        else {
            return;
        };
        let task_id = self.execution.tasks[index].task_state.task_id;
        let position = self.object_sound_position(index);

        self.execution
            .object_events
            .push(MissionObjectEvent::ObjectSound {
                task_id,
                sound_name,
                position,
            });
    }

    /// Resolves one object sound emitter position in render-local metres.
    fn object_sound_position(&self, index: usize) -> WorldVector {
        let task = &self.execution.tasks[index];
        let task_id = task.task_state.task_id;

        match &task.object.behavior {
            ObjectBehavior::Door { state } => state.sound_position(),
            ObjectBehavior::Elevator { state } => {
                state
                    .pose(task_id, |raw| raw.raw_to_local(self.origin_engine))
                    .position
            }
            _ => self
                .task_position_local(task_id)
                .or(task.object.object_core.authored_position)
                .unwrap_or(WorldVector::ZERO),
        }
    }

    /// Advances one `Cabinet` authored search duration and state flags.
    fn step_cabinet(&mut self, index: usize, delta_seconds: f64) {
        let was_in_use = self.task_flag(index, "isInUse");

        if consume_remaining_ticks(
            &mut self.execution.tasks[index]
                .object
                .object_core
                .search_remaining_ticks,
            delta_seconds,
        ) {
            self.complete_cabinet_search(index);
        }

        self.execution.tasks[index].set_flag("isLastInUse", was_in_use);
        self.sync_task_symbols(index);
    }

    /// Advances one active authored terminal hack timer.
    fn advance_terminal_hack(&mut self, index: usize, delta_seconds: f64) {
        if consume_remaining_ticks(
            &mut self.execution.tasks[index]
                .object
                .object_core
                .hack_remaining_ticks,
            delta_seconds,
        ) {
            self.complete_terminal_hack(index);
        }
    }

    /// Advances one `Switch` expression and two-tick press pulse timing.
    fn step_switch(&mut self, index: usize) {
        let was_on = self.task_flag(index, "isOn");

        if let Some(on) = self.expression_truthy(index, "On") {
            self.execution.tasks[index].set_flag("isLastOn", was_on);
            self.execution.tasks[index].set_flag("isOn", on);
        }

        if let Some(pressed_at) = self.execution.tasks[index]
            .object
            .object_core
            .switch_pressed_at
            && self.execution.tick > pressed_at + 2
        {
            let pressed = self.task_flag(index, "isPressed");

            self.execution.tasks[index].set_flag("isLastPressed", pressed);
            self.execution.tasks[index].set_flag("isPressed", false);
        }

        self.sync_task_symbols(index);
    }

    /// Advances one `Terminal` power, explosion and hack pulse state.
    fn step_terminal(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let started = self.execution.tasks[index]
            .object
            .object_core
            .terminal_hacked_at;

        self.step_powered_tba(index, delta_seconds, "isHackedThisTick", started)
    }

    /// Advances one generic TBA activation and completion pulse state.
    fn step_generic_tba(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        if consume_remaining_ticks(
            &mut self.execution.tasks[index]
                .object
                .object_tba
                .activation_remaining_ticks,
            delta_seconds,
        ) {
            self.complete_generic_tba(index);
        }

        let started = self.execution.tasks[index]
            .object
            .object_tba
            .tba_finished_at;

        if self.task_flag(index, "Explodable") {
            return self.step_powered_tba(index, delta_seconds, "isFinishedThisTick", started);
        }

        self.update_on_from_expression(index, "On Expression");
        self.update_tba_in_use_pulse(index);
        self.clear_timed_flag(index, "isFinishedThisTick", started);
        self.sync_task_symbols(index);

        Ok(())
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
        self.update_on_from_expression(index, expression);

        Ok(())
    }

    /// Updates one powered object's on flag from its expression unless exploded.
    fn update_on_from_expression(&mut self, index: usize, expression: &str) {
        if self.task_flag(index, "isExploded") {
            self.execution.tasks[index].set_flag("isOn", false);
        } else if let Some(on) = self.expression_truthy(index, expression) {
            self.execution.tasks[index].set_flag("isOn", on);
        }
    }

    /// Advances the shared two-tick TBA in-use and last-in-use flags.
    fn update_tba_in_use_pulse(&mut self, index: usize) {
        if let Some(used_at) = self.execution.tasks[index].object.object_tba.tba_in_use_at
            && self.execution.tick > used_at + 2
        {
            self.execution.tasks[index].set_flag("isInUse", false);
        }

        let in_use = self.task_flag(index, "isInUse");

        self.execution.tasks[index].set_flag("isLastInUse", in_use);
    }

    /// Clears one pulse flag after its originating tick ages past two ticks.
    fn clear_timed_flag(&mut self, index: usize, field: &str, started_at: Option<u64>) {
        if let Some(tick) = started_at
            && self.execution.tick > tick + 2
        {
            self.execution.tasks[index].set_flag(field, false);
        }
    }

    /// Evaluates alarm-control trigger/alarm expressions under its enable flag.
    fn step_alarm_control(&mut self, index: usize) {
        let enabled = !self.task_flag(index, "isExploded")
            && self
                .expression_truthy(index, "On Expression")
                .unwrap_or(true);

        if !enabled {
            self.execution.tasks[index].set_flag("isTrigger", false);
            self.execution.tasks[index].set_flag("isAlarm", false);
        } else {
            let trigger = self
                .expression_truthy(index, "Trigger Expression")
                .unwrap_or(false);
            let alarm = self
                .expression_truthy(index, "Alarm Expression")
                .unwrap_or(false);

            self.execution.tasks[index].set_flag("isTrigger", trigger);
            self.execution.tasks[index].set_flag("isAlarm", alarm);

            if trigger {
                self.execution.tasks[index]
                    .set_integer("nTriggerLastTick", self.execution.tick as i64);
            }
        }

        let alarm = self.task_flag(index, "isAlarm");
        let previous = self.execution.tasks[index].object.object_core.alarm_active;

        if alarm != previous {
            let task_id = self.execution.tasks[index].task_state.task_id;

            self.execution.tasks[index].object.object_core.alarm_active = alarm;
            self.execution
                .object_events
                .push(MissionObjectEvent::AlarmChanged {
                    task_id,
                    active: alarm,
                });
        }

        self.sync_task_symbols(index);
    }

    /// Advances camera-control enable, detection expression and explosion state.
    fn step_scamera_control(&mut self, index: usize) {
        if self.task_flag(index, "isExploded") {
            self.execution.tasks[index].set_flag("isOn", false);
            self.execution.tasks[index].set_flag("isDetection", false);
        } else {
            if let Some(on) = self.expression_truthy(index, "On Expression") {
                self.execution.tasks[index].set_flag("isOn", on);
            }

            let detection = self
                .expression_truthy(index, "Detection Expression")
                .unwrap_or(false);

            self.execution.tasks[index].set_flag("isDetection", detection);
        }

        self.sync_task_symbols(index);
    }

    /// Advances generator power, backup timer and run/shutdown sound state.
    fn step_generator(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let was_on = self.task_flag(index, "isOn");
        let mut is_on = self.object_power_and_expression(index, "On expression", delta_seconds)?;
        let use_backup = self.task_flag(index, "Use backup timer");

        if use_backup {
            let seconds = self.generator_backup_seconds(index)?;
            let backup = &mut self.execution.tasks[index]
                .object
                .audio
                .generator_backup_ticks;

            if !is_on && backup.is_none() {
                *backup = Some((seconds * 30.0).round() as i64);
            }

            if let Some(ticks) = backup {
                if *ticks < 1 {
                    is_on = true;
                } else {
                    *ticks -= 1;
                }
            }
        }

        self.set_object_power_flags(index, is_on, was_on);
        self.set_loop_for_power(index, is_on, "Run sound");

        if !is_on && was_on {
            self.queue_object_sound(index, "Shutdown sound");
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Reads and validates one generator's authored backup-power delay.
    fn generator_backup_seconds(&self, index: usize) -> Result<f64, GameplayError> {
        let seconds = self.execution.tasks[index]
            .task_state
            .reals
            .get("Seconds until power backup")
            .copied()
            .ok_or_else(|| self.object_error(index, "Generator", "Seconds until power backup"))?;

        if seconds.is_finite() && seconds >= 0.0 {
            return Ok(seconds);
        }

        Err(self.object_value_error(
            index,
            format!("Generator Seconds until power backup is invalid: {seconds}"),
        ))
    }

    /// Advances radio power, deterministic interval scheduling and shutdown sound.
    fn step_radio(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let was_on = self.task_flag(index, "isOn");
        let is_on = self.object_power_and_expression(index, "On expression", delta_seconds)?;

        self.set_object_power_flags(index, is_on, was_on);

        if !is_on {
            if was_on {
                self.queue_object_sound(index, "Shutdown sound");
            }

            self.execution.tasks[index].object.audio.radio_timer_ticks = None;
            self.sync_task_symbols(index);

            return Ok(());
        }

        let task_id = self.execution.tasks[index].task_state.task_id;

        {
            let audio = &mut self.execution.tasks[index].object.audio;

            audio
                .radio_random
                .get_or_insert_with(|| crate::random::PseudoRandomState::seeded(task_id as u32));
            audio.radio_timer_ticks.get_or_insert(0);
        }

        let timer = self.execution.tasks[index]
            .object
            .audio
            .radio_timer_ticks
            .unwrap_or(0);

        if timer > 0 {
            self.execution.tasks[index].object.audio.radio_timer_ticks = Some(timer - 1);
            self.sync_task_symbols(index);

            return Ok(());
        }

        let (choice, next_timer) = {
            let audio = &mut self.execution.tasks[index].object.audio;
            let random = audio
                .radio_random
                .as_mut()
                .expect("radio random state was initialized");
            let choice = random.bounded(4) as usize;
            let next_timer = i64::from(random.bounded(150)) + 150;

            (choice, next_timer)
        };

        self.execution.tasks[index].object.audio.radio_timer_ticks = Some(next_timer);
        self.queue_object_sound(index, &format!("Radio sound {choice}"));
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances siren power and working/faulty sound selection.
    fn step_siren(&mut self, index: usize, delta_seconds: f64) -> Result<(), GameplayError> {
        let was_on = self.task_flag(index, "isOn");

        self.update_explosion(index, delta_seconds)?;

        let is_exploded = self.task_flag(index, "isExploded");
        let is_on = self
            .expression_truthy(index, "On Expression")
            .unwrap_or(false);

        self.set_object_power_flags(index, is_on, was_on);

        let sound_field = match (is_on, is_exploded) {
            (true, true) => Some("Faulty Sound"),
            (true, false) => Some("Working Sound"),
            (false, _) => None,
        };

        self.set_object_looping_sound(index, sound_field);
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances alarm-light expression, destruction and sound/model state edges.
    fn step_alarm_light(&mut self, index: usize) {
        let was_on = self.task_flag(index, "isOn");
        let was_destroyed = self.task_flag(index, "isLastDestroyed");
        let is_destroyed = self.task_flag(index, "isDestroyed");

        if is_destroyed {
            self.set_object_looping_sound(index, None);
            self.set_object_power_flags(index, false, was_on);

            if !was_destroyed {
                self.queue_object_sound(index, "Explode sound");
            }
        } else {
            let is_on = self
                .expression_truthy(index, "On expression")
                .unwrap_or(false);

            self.set_object_power_flags(index, is_on, was_on);
            self.set_loop_for_power(index, is_on, "On sound");
        }

        self.execution.tasks[index].set_flag("isLastDestroyed", is_destroyed);
        self.sync_task_symbols(index);
    }

    /// Advances explosion state and evaluates a powered object's on expression.
    fn object_power_and_expression(
        &mut self,
        index: usize,
        expression: &str,
        delta_seconds: f64,
    ) -> Result<bool, GameplayError> {
        self.update_explosion(index, delta_seconds)?;

        let is_exploded = self.task_flag(index, "isExploded");

        if is_exploded {
            return Ok(false);
        }

        Ok(self.expression_truthy(index, expression).unwrap_or(false))
    }

    /// Publishes current and previous powered-object state flags.
    fn set_object_power_flags(&mut self, index: usize, is_on: bool, was_on: bool) {
        self.execution.tasks[index].set_flag("isOn", is_on);
        self.execution.tasks[index].set_flag("isLastOn", was_on);
    }

    /// Selects or stops a persistent sound field based on powered state.
    pub(in crate::flow) fn set_loop_for_power(&mut self, index: usize, on: bool, field: &str) {
        if on {
            self.set_object_looping_sound(index, Some(field));
        } else {
            self.set_object_looping_sound(index, None);
        }
    }

    /// Returns one fail-closed error for a missing object-authored field.
    fn object_error(&self, index: usize, type_name: &str, field: &str) -> GameplayError {
        self.object_value_error(
            index,
            format!("{type_name} task is missing its {field} field"),
        )
    }

    /// Returns one invalid-value error tied to the task script name.
    fn object_value_error(&self, index: usize, message: String) -> GameplayError {
        GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &self.execution.tasks[index].task_state.script_name,
            message,
        )
    }

    /// Updates one task's persistent authored sound when the selected field changes.
    fn set_object_looping_sound(&mut self, index: usize, field: Option<&str>) {
        let sound = field.and_then(|name| {
            self.execution.tasks[index]
                .task_state
                .texts
                .get(name)
                .map(|sound| sound.trim().to_owned())
                .filter(|sound| !sound.is_empty())
        });
        let audio = &mut self.execution.tasks[index].object.audio;

        if audio.active_sound != sound {
            if sound.is_some() {
                audio.generation = audio.generation.wrapping_add(1);
            }

            audio.active_sound = sound;
        }
    }

    /// Returns persistent authored object sound drives for host audio voices.
    #[must_use]
    pub fn object_sound_drives(&self) -> Vec<crate::flow::types::ConditionalSoundDrive> {
        self.execution
            .tasks
            .iter()
            .enumerate()
            .filter_map(|(index, task)| {
                if !self.task_container_enabled(index) {
                    return None;
                }

                let sound_name = task.object.audio.active_sound.clone()?;
                let task_id = task.task_state.task_id;
                let position = self.object_sound_position(index);
                let placement = match task.task_state.task_type {
                    Some(TaskType::Siren | TaskType::RotatingObject) => {
                        crate::sound::SoundPlaybackPlacement::OwnerTransformed {
                            orientation: task
                                .object
                                .object_core
                                .authored_orientation
                                .map(crate::sound::SoundSourceOrientation::from_raw_angles),
                        }
                    }
                    _ => crate::sound::SoundPlaybackPlacement::Positioned,
                };

                Some(crate::flow::types::ConditionalSoundDrive {
                    playback: crate::flow::types::ConditionalSoundPlayback {
                        sound_name,
                        simple: false,
                        one_shot: false,
                        relative_to_microphone: false,
                        started: true,
                        playing: true,
                        generation: task.object.audio.generation,
                    },
                    sound_task_id: task_id,
                    running: true,
                    position,
                    placement,
                })
            })
            .collect()
    }

    /// Advances rotating-object expression gating, sound and rotation clock.
    fn step_rotating_object(&mut self, index: usize, delta_seconds: f64) {
        let was_on = self.task_flag(index, "isOn");
        let is_destroyed = self.task_flag(index, "isDestroyed");
        let is_on = !is_destroyed
            && self
                .expression_truthy(index, "On expression")
                .unwrap_or(false);

        self.execution.tasks[index].set_flag("isOn", is_on);
        self.execution.tasks[index].set_flag("isLastOn", was_on);
        self.execution.tasks[index].set_flag("isLastDestroyed", is_destroyed);

        if is_on {
            let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
                delta_seconds
            } else {
                0.0
            };

            self.execution.tasks[index].object.audio.rotation_seconds += delta;
            self.set_object_looping_sound(index, Some("Rotate sound"));
        } else {
            self.set_object_looping_sound(index, None);
        }

        self.sync_task_symbols(index);
    }

    /// Evaluates vehicle expression gates and publishes them as task flags.
    fn step_vehicle(&mut self, index: usize) {
        let play_sound = self.expression_truthy(index, "Play sound").unwrap_or(true);
        let open_door = self.expression_truthy(index, "Open door").unwrap_or(false);
        let can_fire = self.expression_truthy(index, "Can fire").unwrap_or(false);

        let task = &mut self.execution.tasks[index];
        task.set_flag("isPlaySound", play_sound);
        task.set_flag("isOpenDoor", open_door);
        task.set_flag("isCanFire", can_fire);
        self.sync_task_symbols(index);
    }

    /// Evaluates one train's authored `Play Sound` expression gate.
    fn step_train(&mut self, index: usize) {
        let enabled = self.expression_truthy(index, "Play Sound").unwrap_or(true);

        self.execution.tasks[index].set_flag("isPlaySound", enabled);
        self.sync_task_symbols(index);
    }

    /// Evaluates the authored fence expression with recovered round-to-even truth.
    fn step_fence(&mut self, index: usize) {
        let task = &self.execution.tasks[index];
        let active = if let Some(value) = task.task_state.flags.get("Electric Expression") {
            *value
        } else if let Some(value) = task.task_state.integers.get("Electric Expression") {
            *value != 0
        } else {
            task.task_state
                .reals
                .get("Electric Expression")
                .is_some_and(|value| value.round_ties_even() != 0.0)
        };

        if let super::state::ObjectBehavior::Fence { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            state.active = active;
        }
    }

    /// Evaluates AI gun-holder enable and team expressions.
    fn step_ai_gun_holder(&mut self, index: usize) {
        let active = self
            .expression_truthy(index, "On expression")
            .unwrap_or(false);
        let team = self
            .expression_number(index, "Team expression")
            .map(|value| {
                if value.is_finite() {
                    value.round_ties_even() as i32
                } else {
                    0
                }
            })
            .unwrap_or(1);

        self.execution.tasks[index].set_flag("isOn", active);
        self.execution.tasks[index]
            .object
            .object_core
            .ai_gun_holder_team = team;
        self.sync_task_symbols(index);
    }

    /// Evaluates one loaded visibility expression into a task boolean flag.
    fn step_visibility(&mut self, index: usize, expression: &str, flag: &str) {
        let visible = self.expression_truthy(index, expression).unwrap_or(false);

        self.execution.tasks[index].set_flag(flag, visible);
        self.sync_task_symbols(index);
    }

    /// Returns one previously evaluated numeric expression value for a task.
    pub(in crate::flow) fn expression_number(&self, index: usize, name: &str) -> Option<f64> {
        if let Some(value) = self.execution.tasks[index].task_state.integers.get(name) {
            return Some(*value as f64);
        }

        if let Some(value) = self.execution.tasks[index].task_state.reals.get(name) {
            return Some(*value);
        }

        self.execution.tasks[index]
            .task_state
            .flags
            .get(name)
            .map(|value| f64::from(u8::from(*value)))
    }

    /// Returns a previously evaluated boolean expression value for one task.
    pub(in crate::flow) fn expression_truthy(&self, index: usize, name: &str) -> Option<bool> {
        if let Some(value) = self.execution.tasks[index].task_state.flags.get(name) {
            return Some(*value);
        }

        if let Some(value) = self.execution.tasks[index].task_state.integers.get(name) {
            return Some(*value != 0);
        }

        self.execution.tasks[index]
            .task_state
            .reals
            .get(name)
            .map(|value| value.round_ties_even() != 0.0)
    }
}

/// Advances one optional remaining-tick timer and reports completion.
fn consume_remaining_ticks(remaining: &mut Option<f64>, delta_seconds: f64) -> bool {
    let Some(ticks) = remaining else {
        return false;
    };

    *ticks -= ticks_from_seconds(delta_seconds) as f64;

    *ticks <= 0.0
}
