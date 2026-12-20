//! Expression-driven object task-state updates.

use crate::error::GameplayError;
use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::state::ticks_from_seconds;

impl MissionFlowRuntime {
    /// Evaluates and publishes one object task's expression-driven state.
    pub(in crate::flow) fn step_object_task(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let type_name = self.tasks[index].type_name.clone();

        match type_name.as_str() {
            "AnimTask" => self.step_anim_task(index, delta_seconds),
            "Door" => self.step_door(index, delta_seconds),
            "Switch" => self.step_switch(index),
            "Terminal" => self.step_terminal(index, delta_seconds),
            "GenericTBA" | "PlaceExplosiveTBA" => self.step_generic_tba(index, delta_seconds),
            "AlarmControl" => {
                self.update_explosion(index, delta_seconds);
                self.step_alarm_control(index);
            }
            "SCamera" => self.step_scamera(index),
            "SCameraControl" => {
                self.update_explosion(index, delta_seconds);
                self.step_scamera_control(index);
            }
            "ExplodeObject" => self.update_explosion(index, delta_seconds),
            "Generator" | "Radio" => self.step_on_off_object(index, delta_seconds),
            "GuardGenerator" => self.step_guard_generator(index),
            _ => {}
        }

        Ok(())
    }

    /// Advances one `AnimTask` play flag and processed tick count.
    fn step_anim_task(&mut self, index: usize, delta_seconds: f64) {
        let has_run = self.tasks[index]
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let running = if has_run {
            self.expression_truthy(index, "Run").unwrap_or(false)
        } else {
            self.task_flag(index, "isRun")
        };

        if running {
            let ticks = ticks_from_seconds(delta_seconds) as i64;

            if ticks > 0 {
                let value = self.tasks[index]
                    .integers
                    .entry("nTick".to_owned())
                    .or_insert(0);

                *value += ticks;
            }
        }

        self.tasks[index].flags.insert("isRun".to_owned(), running);
        self.sync_task_symbols(index);
    }

    /// Advances one `Door` lock, open/close request and interpolation state.
    fn step_door(&mut self, index: usize, delta_seconds: f64) {
        let picked = self.task_flag(index, "isPicked");

        if let Some(locked) = self.expression_truthy(index, "Locked expression") {
            self.tasks[index]
                .flags
                .insert("isLocked".to_owned(), locked && !picked);
        }

        if picked {
            self.tasks[index].flags.insert("isLocked".to_owned(), false);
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
            .unwrap_or(1.0);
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

        self.tasks[index]
            .flags
            .insert("isLastOpen".to_owned(), was_open);
        self.tasks[index]
            .flags
            .insert("isLastClosed".to_owned(), was_closed);
        self.tasks[index].flags.insert("isOpen".to_owned(), is_open);
        self.tasks[index]
            .flags
            .insert("isClosed".to_owned(), is_closed);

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

        self.tasks[index]
            .integers
            .insert("nDoorOpenTicks".to_owned(), open_ticks);
        self.tasks[index].object.door_open_requested = requested;
        self.tasks[index].object.door_progress = progress;
        self.sync_task_symbols(index);
    }

    /// Advances one `Switch` expression and two-tick press pulse timing.
    fn step_switch(&mut self, index: usize) {
        let was_on = self.task_flag(index, "isOn");

        if let Some(on) = self.expression_truthy(index, "On") {
            self.tasks[index]
                .flags
                .insert("isLastOn".to_owned(), was_on);
            self.tasks[index].flags.insert("isOn".to_owned(), on);
        }

        if let Some(pressed_at) = self.tasks[index].object.switch_pressed_at
            && self.tick > pressed_at + 2
        {
            let pressed = self.task_flag(index, "isPressed");

            self.tasks[index]
                .flags
                .insert("isLastPressed".to_owned(), pressed);
            self.tasks[index]
                .flags
                .insert("isPressed".to_owned(), false);
        }

        self.sync_task_symbols(index);
    }

    /// Advances one `Terminal` power, explosion and hack pulse state.
    fn step_terminal(&mut self, index: usize, delta_seconds: f64) {
        self.update_powered_object(index, delta_seconds, "On Expression");
        self.update_tba_in_use_pulse(index);
        self.clear_timed_flag(
            index,
            "isHackedThisTick",
            self.tasks[index].object.terminal_hacked_at,
        );
        self.sync_task_symbols(index);
    }

    /// Advances one generic TBA activation and completion pulse state.
    fn step_generic_tba(&mut self, index: usize, delta_seconds: f64) {
        self.update_powered_object(index, delta_seconds, "On Expression");
        self.update_tba_in_use_pulse(index);
        self.clear_timed_flag(
            index,
            "isFinishedThisTick",
            self.tasks[index].object.tba_finished_at,
        );
        self.sync_task_symbols(index);
    }

    /// Evaluates a named object power expression and explosion state.
    fn update_powered_object(&mut self, index: usize, delta_seconds: f64, expression: &str) {
        self.update_explosion(index, delta_seconds);

        if self.task_flag(index, "isExploded") {
            self.tasks[index].flags.insert("isOn".to_owned(), false);
        } else if let Some(on) = self.expression_truthy(index, expression) {
            self.tasks[index].flags.insert("isOn".to_owned(), on);
        }
    }

    /// Advances the shared two-tick TBA in-use and last-in-use flags.
    fn update_tba_in_use_pulse(&mut self, index: usize) {
        if let Some(used_at) = self.tasks[index].object.tba_in_use_at
            && self.tick > used_at + 2
        {
            self.tasks[index].flags.insert("isInUse".to_owned(), false);
        }

        let in_use = self.task_flag(index, "isInUse");

        self.tasks[index]
            .flags
            .insert("isLastInUse".to_owned(), in_use);
    }

    /// Clears one pulse flag after its originating tick ages past two ticks.
    fn clear_timed_flag(&mut self, index: usize, field: &str, started_at: Option<u64>) {
        if let Some(tick) = started_at
            && self.tick > tick + 2
        {
            self.tasks[index].flags.insert(field.to_owned(), false);
        }
    }

    /// Evaluates alarm-control trigger/alarm expressions under its enable flag.
    fn step_alarm_control(&mut self, index: usize) {
        let enabled = !self.task_flag(index, "isExploded")
            && self
                .expression_truthy(index, "On Expression")
                .unwrap_or(true);

        if !enabled {
            self.tasks[index]
                .flags
                .insert("isTrigger".to_owned(), false);
            self.tasks[index].flags.insert("isAlarm".to_owned(), false);
        } else {
            let trigger = self
                .expression_truthy(index, "Trigger Expression")
                .unwrap_or(false);
            let alarm = self
                .expression_truthy(index, "Alarm Expression")
                .unwrap_or(false);

            self.tasks[index]
                .flags
                .insert("isTrigger".to_owned(), trigger);
            self.tasks[index].flags.insert("isAlarm".to_owned(), alarm);

            if trigger {
                self.tasks[index]
                    .integers
                    .insert("nTriggerLastTick".to_owned(), self.tick as i64);
            }
        }

        self.sync_task_symbols(index);
    }

    /// Advances camera enable, explosion and detection state.
    fn step_scamera(&mut self, index: usize) {
        let was_detection = self.task_flag(index, "isDetection");
        let exploded = self.task_flag(index, "isExploded");

        if exploded {
            self.tasks[index].object.camera_active = false;
            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), false);
        } else if let Some(active) = self.expression_truthy(index, "On Expression") {
            self.tasks[index].object.camera_active = active;

            if !active {
                self.tasks[index]
                    .flags
                    .insert("isDetection".to_owned(), false);
            }
        }

        self.tasks[index]
            .flags
            .insert("isLastDetection".to_owned(), was_detection);
        self.sync_task_symbols(index);
    }

    /// Advances camera-control enable, detection expression and explosion state.
    fn step_scamera_control(&mut self, index: usize) {
        if self.task_flag(index, "isExploded") {
            self.tasks[index].flags.insert("isOn".to_owned(), false);
            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), false);
        } else {
            if let Some(on) = self.expression_truthy(index, "On Expression") {
                self.tasks[index].flags.insert("isOn".to_owned(), on);
            }

            let detection = self
                .expression_truthy(index, "Detection Expression")
                .unwrap_or(false);

            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), detection);
        }

        self.sync_task_symbols(index);
    }

    /// Advances generator or radio power expressions and explosion state.
    fn step_on_off_object(&mut self, index: usize, delta_seconds: f64) {
        self.update_powered_object(index, delta_seconds, "On expression");
        self.sync_task_symbols(index);
    }

    /// Evaluates guard-generator enable state from its generate expression.
    fn step_guard_generator(&mut self, index: usize) {
        let on = self
            .expression_truthy(index, "Generate guards")
            .unwrap_or(false);

        self.tasks[index].flags.insert("isOn".to_owned(), on);
        self.sync_task_symbols(index);
    }

    /// Applies scripted explosion expression and delay to one object task.
    fn update_explosion(&mut self, index: usize, delta_seconds: f64) {
        if self.task_flag(index, "isExploded") {
            return;
        }

        let triggered = self
            .expression_truthy(index, "Explosion expression")
            .unwrap_or(false);

        if !triggered {
            return;
        }

        let delay = self.tasks[index]
            .reals
            .get("Explosion delay")
            .copied()
            .unwrap_or(0.0);
        let delay_ticks = (delay * 30.0).round() as i64;

        if delay_ticks <= 0 {
            self.tasks[index]
                .flags
                .insert("isExploded".to_owned(), true);
            self.tasks[index].object.explosion_countdown = None;

            return;
        }

        let remaining = self.tasks[index]
            .object
            .explosion_countdown
            .unwrap_or(delay_ticks);
        let remaining = remaining - ticks_from_seconds(delta_seconds) as i64;

        if remaining <= 0 {
            self.tasks[index]
                .flags
                .insert("isExploded".to_owned(), true);
            self.tasks[index].object.explosion_countdown = None;
        } else {
            self.tasks[index].object.explosion_countdown = Some(remaining);
        }
    }

    /// Returns a previously evaluated boolean expression value for one task.
    fn expression_truthy(&self, index: usize, name: &str) -> Option<bool> {
        if let Some(value) = self.tasks[index].flags.get(name) {
            return Some(*value);
        }

        self.tasks[index]
            .integers
            .get(name)
            .map(|value| *value != 0)
    }
}
