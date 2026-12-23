//! AIFunction setter, query and animation callback helpers.

use igix_qvm::{BootstrapError, Value, VmArguments};

use crate::error::{GameplayError, GameplayErrorKind};

use super::args::{AiRuntimeArgs, float_value, int_value};
use super::host::{AiRuntime, AnimationEntry, RAW_UNITS_PER_METRE};

/// Maximum weighted animation entries retained per agent.
const MAX_ANIMATION_ENTRIES: usize = 5;

/// Minimum total weighted duration before uniform selection is used.
const WEIGHTED_TOTAL_THRESHOLD: f64 = 0.01;

/// Simple integer setting selector for script setter callbacks.
#[derive(Clone, Copy)]
pub(super) enum IntSetting {
    /// Alarm trigger task id.
    AlarmTriggerId,

    /// Alarm control task id.
    AlarmControlId,

    /// Alarm access mode compared by scripts against before/after-combat constants.
    AlarmAccess,

    /// Gunner task id.
    GunnerId,

    /// Death animation override.
    DeathAnimation,

    /// Invulnerability setting.
    Invulnerability,

    /// Instant-death setting with recovered inversion.
    InstantDeath,

    /// Priority event registration.
    PriorityEvent,
}

/// Vision length setter selector.
#[derive(Clone, Copy)]
pub(super) enum LengthSetting {
    /// Primary length and alarm lower bound.
    Primary,

    /// Overwrites only the alarm vision length in raw units.
    Alarm,

    /// Secondary length and alarm lower bound.
    Secondary,

    /// Overwrites only the secondary alarm vision length in raw units.
    SecondaryAlarm,
}

/// Vision angle setter selector.
#[derive(Clone, Copy)]
pub(super) enum AngleSetting {
    /// Primary view alpha.
    PrimaryAlpha,

    /// Primary view gamma.
    PrimaryGamma,

    /// Secondary view alpha.
    SecondaryAlpha,

    /// Secondary view gamma.
    SecondaryGamma,
}

/// Indexed script slot family selector.
#[derive(Clone, Copy)]
pub(super) enum ScriptSlotKind {
    /// Integer script slot table.
    Integer,

    /// Real script slot table.
    Real,
}

/// Extension methods for AI script intrinsic callbacks.
pub(super) trait AiFunctionSetters {
    /// Applies one integer setter selected by its setting kind.
    fn set_int(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: IntSetting,
    ) -> Result<Value, BootstrapError>;

    /// Applies one vision length setter in raw units.
    fn set_length(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: LengthSetting,
    ) -> Result<Value, BootstrapError>;

    /// Applies one vision angle setter converting degrees to radians.
    fn set_angle(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: AngleSetting,
    ) -> Result<Value, BootstrapError>;

    /// Stores one indexed script slot value.
    fn set_slot(
        &mut self,
        arguments: &mut VmArguments<'_>,
        kind: ScriptSlotKind,
    ) -> Result<Value, BootstrapError>;

    /// Draws a uniform deterministic random value below the supplied maximum.
    fn get_random_value(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError>;

    /// Returns the alarm trigger distance or `-1` when no trigger is configured.
    fn get_alarm_trigger_distance(&mut self) -> Result<Value, BootstrapError>;

    /// Evaluates dormant animation interval arguments and returns the callback count.
    fn set_animation_interval(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError>;

    /// Appends one weighted animation selection entry up to the recovered cap.
    fn add_animation_entry(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError>;

    /// Selects one animation clip id by uniform or weighted deterministic roll.
    fn get_animation_to_play(&mut self) -> Result<Value, BootstrapError>;

    /// Records that an alert response was sent for the current event.
    fn set_send_response(&mut self) -> Result<Value, BootstrapError>;
}

impl AiFunctionSetters for AiRuntime {
    /// Applies one integer setter selected by its setting kind.
    fn set_int(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: IntSetting,
    ) -> Result<Value, BootstrapError> {
        let value = self.arg_int(arguments, 0)?;

        match setting {
            IntSetting::AlarmTriggerId => self.state_mut().alarm.alarm_trigger_id = value,
            IntSetting::AlarmControlId => self.state_mut().alarm.alarm_control_id = value,
            IntSetting::AlarmAccess => self.state_mut().alarm.alarm_access = value,
            IntSetting::GunnerId => {
                let state = self.state_mut();

                state.gunner.gunner_id = value;
                state.gunner.gunner_status = 0;
            }
            IntSetting::DeathAnimation => self.state_mut().core.death_animation = value,
            IntSetting::Invulnerability => self.state_mut().core.invulnerability = value,
            IntSetting::InstantDeath => self.state_mut().core.instant_death = value == 0,
            IntSetting::PriorityEvent => {
                self.state_mut().core.event_priorities.insert(value);
            }
        }

        Ok(int_value(1))
    }

    /// Applies one vision length setter in raw units.
    fn set_length(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: LengthSetting,
    ) -> Result<Value, BootstrapError> {
        let raw = f64::from(self.arg_float(arguments, 0)?) * f64::from(RAW_UNITS_PER_METRE);

        match setting {
            LengthSetting::Primary => {
                let state = self.state_mut();
                state.view.view_length = raw;
                state.alarm.alarm_view_length = state.alarm.alarm_view_length.max(raw);
            }
            LengthSetting::Alarm => self.state_mut().alarm.alarm_view_length = raw,
            LengthSetting::Secondary => {
                let state = self.state_mut();
                state.secondary_view.secondary_view_length = raw;
                state.secondary_view.secondary_alarm_view_length =
                    state.secondary_view.secondary_alarm_view_length.max(raw);
            }
            LengthSetting::SecondaryAlarm => {
                self.state_mut().secondary_view.secondary_alarm_view_length = raw
            }
        }

        Ok(int_value(1))
    }

    /// Applies one vision angle setter converting degrees to radians.
    fn set_angle(
        &mut self,
        arguments: &mut VmArguments<'_>,
        setting: AngleSetting,
    ) -> Result<Value, BootstrapError> {
        let radians = f64::from(self.arg_float(arguments, 0)?.to_radians());

        match setting {
            AngleSetting::PrimaryAlpha => self.state_mut().view.view_alpha_radians = radians,
            AngleSetting::PrimaryGamma => self.state_mut().view.view_gamma_radians = radians,
            AngleSetting::SecondaryAlpha => {
                self.state_mut().secondary_view.secondary_view_alpha_radians = radians
            }
            AngleSetting::SecondaryGamma => {
                self.state_mut().secondary_view.secondary_view_gamma_radians = radians
            }
        }

        Ok(int_value(1))
    }

    /// Stores one indexed script slot value.
    fn set_slot(
        &mut self,
        arguments: &mut VmArguments<'_>,
        kind: ScriptSlotKind,
    ) -> Result<Value, BootstrapError> {
        let index = self.arg_int(arguments, 0)?;

        match kind {
            ScriptSlotKind::Integer => {
                let value = self.arg_int(arguments, 1)?;

                self.state_mut().script.script_integers.insert(index, value);
            }
            ScriptSlotKind::Real => {
                let value = f64::from(self.arg_float(arguments, 1)?);

                self.state_mut().script.script_reals.insert(index, value);
            }
        }

        Ok(int_value(1))
    }

    /// Draws a uniform deterministic random value below the supplied maximum.
    fn get_random_value(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let maximum = f64::from(self.arg_float(arguments, 0)?);
        let value = self.state_mut().random.next_unit() * maximum;

        Ok(float_value(value))
    }

    /// Returns the alarm trigger distance or `-1` when no trigger is configured.
    fn get_alarm_trigger_distance(&mut self) -> Result<Value, BootstrapError> {
        if self.state().alarm.alarm_trigger_id == -1 {
            return Ok(float_value(-1.0));
        }

        Ok(float_value(self.state().event_distance_raw()))
    }

    /// Stores the animation event interval and draws its initial deterministic delay.
    fn set_animation_interval(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let minimum_seconds = self.arg_float(arguments, 0)?;
        let maximum_seconds = self.arg_float(arguments, 1)?;

        if !minimum_seconds.is_finite()
            || !maximum_seconds.is_finite()
            || minimum_seconds < 0.0
            || maximum_seconds < 0.0
        {
            self.state_mut().record_failure(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                "common/ai",
                format!(
                    "AIFunction_SetAnimationInterval expects finite non-negative seconds, found {minimum_seconds}, {maximum_seconds}"
                ),
            ));

            return Ok(int_value(2));
        }

        let minimum_ticks = (f64::from(minimum_seconds) * 30.0).round() as i32;
        let maximum_ticks = (f64::from(maximum_seconds) * 30.0).round() as i32;
        let offset = self.state_mut().random.bounded(maximum_ticks.max(0) as u32) as i32;
        let state = self.state_mut();

        state.core.animation.interval_min_ticks = minimum_ticks;
        state.core.animation.interval_max_ticks = maximum_ticks;
        state.core.animation.interval_remaining_ticks = minimum_ticks + offset;

        Ok(int_value(2))
    }

    /// Appends one weighted animation selection entry up to the recovered cap.
    fn add_animation_entry(
        &mut self,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let clip_id = self.arg_int(arguments, 0)?;
        let duration = f64::from(self.arg_float(arguments, 1)?);

        if self.state().core.animation.entries.len() < MAX_ANIMATION_ENTRIES {
            self.state_mut()
                .core
                .animation
                .entries
                .push(AnimationEntry { clip_id, duration });
        }

        Ok(int_value(2))
    }

    /// Selects one animation clip id by uniform or weighted deterministic roll.
    fn get_animation_to_play(&mut self) -> Result<Value, BootstrapError> {
        let count = self.state().core.animation.entries.len();

        if count == 0 {
            return Ok(int_value(-1));
        }

        let total = self
            .state()
            .core
            .animation
            .entries
            .iter()
            .map(|entry| entry.duration)
            .sum::<f64>();

        if total < WEIGHTED_TOTAL_THRESHOLD {
            let index = self.state_mut().random.bounded(count as u32) as usize;

            return Ok(int_value(
                self.state().core.animation.entries[index].clip_id,
            ));
        }

        let mut remaining = self.state_mut().random.next_unit() * total;

        let clip_ids: Vec<(i32, f64)> = self
            .state()
            .core
            .animation
            .entries
            .iter()
            .map(|entry| (entry.clip_id, entry.duration))
            .collect();

        for (clip_id, duration) in clip_ids {
            remaining -= duration;

            if remaining <= 0.0 {
                return Ok(int_value(clip_id));
            }
        }

        Ok(int_value(
            self.state()
                .core
                .animation
                .entries
                .last()
                .map_or(-1, |entry| entry.clip_id),
        ))
    }

    /// Records that an alert response was sent for the current event.
    fn set_send_response(&mut self) -> Result<Value, BootstrapError> {
        self.state_mut().response_state.response_sent = true;

        Ok(int_value(0))
    }
}

impl ScriptSlotKind {
    /// Reads one indexed script slot value, defaulting to zero.
    pub(super) fn get(
        self,
        runtime: &mut AiRuntime,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let index = runtime.arg_int(arguments, 0)?;

        match self {
            ScriptSlotKind::Integer => {
                let value = runtime
                    .state()
                    .script
                    .script_integers
                    .get(&index)
                    .copied()
                    .unwrap_or_default();

                Ok(int_value(value))
            }
            ScriptSlotKind::Real => {
                let value = runtime
                    .state()
                    .script
                    .script_reals
                    .get(&index)
                    .copied()
                    .unwrap_or_default();

                Ok(float_value(value))
            }
        }
    }
}
