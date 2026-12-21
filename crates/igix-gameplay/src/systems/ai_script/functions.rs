//! AIFunction_* intrinsic callbacks over one script host state.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::args::{AiRuntimeArgs, float_value, int_value};
use super::host::{AiRuntime, AiRuntimeHost, AnimationEntry, RAW_UNITS_PER_METRE};

/// Maximum weighted animation entries retained per agent.
const MAX_ANIMATION_ENTRIES: usize = 5;

/// Minimum total weighted duration before uniform selection is used.
const WEIGHTED_TOTAL_THRESHOLD: f64 = 0.01;

/// Simple integer setting selector for script setter callbacks.
#[derive(Clone, Copy)]
enum IntSetting {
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
enum LengthSetting {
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
enum AngleSetting {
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
enum ScriptSlotKind {
    /// Integer script slot table.
    Integer,

    /// Real script slot table.
    Real,
}

/// Binds native `AIFunction_*` callbacks onto an AI runtime.
pub(super) trait AiFunctionBindings {
    /// Registers all native `AIFunction_*` callbacks on the AI runtime registry.
    fn register_ai_functions(&mut self) -> Result<(), BootstrapError>;
}

impl AiFunctionBindings for AiRuntime {
    fn register_ai_functions(&mut self) -> Result<(), BootstrapError> {
        register_view_setters(self)?;
        register_setters(self)?;
        register_queries(self)?;

        Ok(())
    }
}

/// Registers primary and secondary vision range setters.
fn register_view_setters(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_function("AIFunction_SetViewLength", |runtime, args| {
        set_length(runtime, args, LengthSetting::Primary)
    })?;
    registry.register_function("AIFunction_SetAlarmViewLength", |runtime, args| {
        set_length(runtime, args, LengthSetting::Alarm)
    })?;
    registry.register_function("AIFunction_SetViewAlpha", |runtime, args| {
        set_angle(runtime, args, AngleSetting::PrimaryAlpha)
    })?;
    registry.register_function("AIFunction_SetViewGamma", |runtime, args| {
        set_angle(runtime, args, AngleSetting::PrimaryGamma)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewLength", |runtime, args| {
        set_length(runtime, args, LengthSetting::Secondary)
    })?;
    registry.register_function("AIFunction_SetSecondaryAlarmViewLength", |runtime, args| {
        set_length(runtime, args, LengthSetting::SecondaryAlarm)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewAlpha", |runtime, args| {
        set_angle(runtime, args, AngleSetting::SecondaryAlpha)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewGamma", |runtime, args| {
        set_angle(runtime, args, AngleSetting::SecondaryGamma)
    })?;

    Ok(())
}

/// Registers script-owned behavioral state setters.
fn register_setters(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_function("AIFunction_RemoveAlarmActions", |_runtime, _args| {
        Ok(int_value(1))
    })?;
    registry.register_function("AIFunction_SetEventPriority", |runtime, args| {
        set_int(runtime, args, IntSetting::PriorityEvent)
    })?;
    registry.register_function("AIFunction_SetInvulnerability", |runtime, args| {
        set_int(runtime, args, IntSetting::Invulnerability)
    })?;
    registry.register_function("AIFunction_SetInstantDeath", |runtime, args| {
        set_int(runtime, args, IntSetting::InstantDeath)
    })?;
    registry.register_function("AIFunction_SetDeathAnimation", |runtime, args| {
        set_int(runtime, args, IntSetting::DeathAnimation)
    })?;
    registry.register_function("AIFunction_SetAlarmTriggerID", |runtime, args| {
        set_int(runtime, args, IntSetting::AlarmTriggerId)
    })?;
    registry.register_function("AIFunction_SetAlarmControlID", |runtime, args| {
        set_int(runtime, args, IntSetting::AlarmControlId)
    })?;
    registry.register_function("AIFunction_SetAlarmAccess", |runtime, args| {
        set_int(runtime, args, IntSetting::AlarmAccess)
    })?;
    registry.register_function("AIFunction_SetGunnerID", |runtime, args| {
        set_int(runtime, args, IntSetting::GunnerId)
    })?;
    registry.register_function("AIFunction_SetScriptIntegerValue", |runtime, args| {
        set_slot(runtime, args, ScriptSlotKind::Integer)
    })?;
    registry.register_function("AIFunction_SetScriptRealValue", |runtime, args| {
        set_slot(runtime, args, ScriptSlotKind::Real)
    })?;

    Ok(())
}

/// Registers script-visible state queries and animation helpers.
fn register_queries(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_function("AIFunction_DefaultHandler", |runtime, _args| {
        Ok(int_value(runtime.run_default_handler()))
    })?;
    registry.register_function("AIFunction_GetAlarmTriggerID", |runtime, _args| {
        Ok(int_value(runtime.state().alarm_trigger_id))
    })?;
    registry.register_function("AIFunction_GetAlarmControlID", |runtime, _args| {
        Ok(int_value(runtime.state().alarm_control_id))
    })?;
    registry.register_function("AIFunction_GetAlarmAccess", |runtime, _args| {
        Ok(int_value(runtime.state().alarm_access))
    })?;
    registry.register_function("AIFunction_GetGunnerID", |runtime, _args| {
        Ok(int_value(runtime.state().gunner_id))
    })?;
    registry.register_function("AIFunction_GetAlarmControlStatus", |runtime, _args| {
        Ok(int_value(runtime.state().alarm_control_status))
    })?;
    registry.register_function("AIFunction_GetGunnerStatus", |runtime, _args| {
        Ok(int_value(runtime.state().gunner_status))
    })?;
    registry.register_function("AIFunction_GetScriptIntegerValue", |runtime, args| {
        get_slot(ScriptSlotKind::Integer, runtime, args)
    })?;
    registry.register_function("AIFunction_GetCurrentEventType", |runtime, _args| {
        Ok(int_value(runtime.state().current_event_type))
    })?;
    registry.register_function("AIFunction_IsEventBehind", |runtime, _args| {
        Ok(int_value(i32::from(runtime.state().event_is_behind())))
    })?;
    registry.register_function("AIFunction_GetScriptRealValue", |runtime, args| {
        get_slot(ScriptSlotKind::Real, runtime, args)
    })?;
    registry.register_function("AIFunction_GetRandomValue", get_random_value)?;
    registry.register_function("AIFunction_GetEventDistance", |runtime, _args| {
        Ok(float_value(runtime.state().event_distance_raw()))
    })?;
    registry.register_function("AIFunction_GetAlarmTriggerDistance", |runtime, _args| {
        get_alarm_trigger_distance(runtime)
    })?;
    registry.register_function("AIFunction_SetAnimationInterval", set_animation_interval)?;
    registry.register_function("AIFunction_AddAnimationEntry", add_animation_entry)?;
    registry.register_function("AIFunction_GetAnimationToPlay", |runtime, _args| {
        get_animation_to_play(runtime)
    })?;
    registry.register_function("AIFunction_SendResponse", |runtime, _args| {
        set_send_response(runtime)
    })?;

    Ok(())
}

/// Applies one integer setter selected by its setting kind.
fn set_int(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    setting: IntSetting,
) -> Result<Value, BootstrapError> {
    let value = runtime.arg_int(arguments, 0)?;

    match setting {
        IntSetting::AlarmTriggerId => runtime.state_mut().alarm_trigger_id = value,
        IntSetting::AlarmControlId => runtime.state_mut().alarm_control_id = value,
        IntSetting::AlarmAccess => runtime.state_mut().alarm_access = value,
        IntSetting::GunnerId => {
            let state = runtime.state_mut();

            state.gunner_id = value;
            state.gunner_status = 0;
        }
        IntSetting::DeathAnimation => runtime.state_mut().death_animation = value,
        IntSetting::Invulnerability => runtime.state_mut().invulnerability = value,
        IntSetting::InstantDeath => runtime.state_mut().instant_death = value == 0,
        IntSetting::PriorityEvent => {
            runtime.state_mut().event_priorities.insert(value);
        }
    }

    Ok(int_value(1))
}

/// Applies one vision length setter in raw units.
fn set_length(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    setting: LengthSetting,
) -> Result<Value, BootstrapError> {
    let raw = f64::from(runtime.arg_float(arguments, 0)?) * f64::from(RAW_UNITS_PER_METRE);

    match setting {
        LengthSetting::Primary => {
            let state = runtime.state_mut();
            state.view_length = raw;
            state.alarm_view_length = state.alarm_view_length.max(raw);
        }
        LengthSetting::Alarm => runtime.state_mut().alarm_view_length = raw,
        LengthSetting::Secondary => {
            let state = runtime.state_mut();
            state.secondary_view_length = raw;
            state.secondary_alarm_view_length = state.secondary_alarm_view_length.max(raw);
        }
        LengthSetting::SecondaryAlarm => runtime.state_mut().secondary_alarm_view_length = raw,
    }

    Ok(int_value(1))
}

/// Applies one vision angle setter converting degrees to radians.
fn set_angle(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    setting: AngleSetting,
) -> Result<Value, BootstrapError> {
    let radians = f64::from(runtime.arg_float(arguments, 0)?.to_radians());

    match setting {
        AngleSetting::PrimaryAlpha => runtime.state_mut().view_alpha_radians = radians,
        AngleSetting::PrimaryGamma => runtime.state_mut().view_gamma_radians = radians,
        AngleSetting::SecondaryAlpha => runtime.state_mut().secondary_view_alpha_radians = radians,
        AngleSetting::SecondaryGamma => runtime.state_mut().secondary_view_gamma_radians = radians,
    }

    Ok(int_value(1))
}

/// Stores one indexed script slot value.
fn set_slot(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    kind: ScriptSlotKind,
) -> Result<Value, BootstrapError> {
    let index = runtime.arg_int(arguments, 0)?;

    match kind {
        ScriptSlotKind::Integer => {
            let value = runtime.arg_int(arguments, 1)?;

            runtime.state_mut().script_integers.insert(index, value);
        }
        ScriptSlotKind::Real => {
            let value = f64::from(runtime.arg_float(arguments, 1)?);

            runtime.state_mut().script_reals.insert(index, value);
        }
    }

    Ok(int_value(1))
}

/// Reads one indexed script slot value, defaulting to zero.
fn get_slot(
    kind: ScriptSlotKind,
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let index = runtime.arg_int(arguments, 0)?;

    match kind {
        ScriptSlotKind::Integer => {
            let value = runtime
                .state()
                .script_integers
                .get(&index)
                .copied()
                .unwrap_or_default();

            Ok(int_value(value))
        }
        ScriptSlotKind::Real => {
            let value = runtime
                .state()
                .script_reals
                .get(&index)
                .copied()
                .unwrap_or_default();

            Ok(float_value(value))
        }
    }
}

/// Draws a uniform deterministic random value below the supplied maximum.
fn get_random_value(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let maximum = f64::from(runtime.arg_float(arguments, 0)?);
    let value = runtime.state_mut().random.next_unit() * maximum;

    Ok(float_value(value))
}

/// Returns the alarm trigger distance or `-1` when no trigger is configured.
fn get_alarm_trigger_distance(runtime: &mut AiRuntime) -> Result<Value, BootstrapError> {
    if runtime.state().alarm_trigger_id == -1 {
        return Ok(float_value(-1.0));
    }

    Ok(float_value(runtime.state().event_distance_raw()))
}

/// Evaluates dormant animation interval arguments and returns the callback count.
fn set_animation_interval(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let _minimum = runtime.arg_float(arguments, 0)?;
    let _maximum = runtime.arg_float(arguments, 1)?;

    Ok(int_value(2))
}

/// Appends one weighted animation selection entry up to the recovered cap.
fn add_animation_entry(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let clip_id = runtime.arg_int(arguments, 0)?;
    let duration = f64::from(runtime.arg_float(arguments, 1)?);

    if runtime.state().animation_entries.len() < MAX_ANIMATION_ENTRIES {
        runtime
            .state_mut()
            .animation_entries
            .push(AnimationEntry { clip_id, duration });
    }

    Ok(int_value(2))
}

/// Selects one animation clip id by uniform or weighted deterministic roll.
fn get_animation_to_play(runtime: &mut AiRuntime) -> Result<Value, BootstrapError> {
    let count = runtime.state().animation_entries.len();

    if count == 0 {
        return Ok(int_value(-1));
    }

    let total = runtime
        .state()
        .animation_entries
        .iter()
        .map(|entry| entry.duration)
        .sum::<f64>();

    if total < WEIGHTED_TOTAL_THRESHOLD {
        let index = runtime.state_mut().random.bounded(count as u32) as usize;

        return Ok(int_value(runtime.state().animation_entries[index].clip_id));
    }

    let mut remaining = runtime.state_mut().random.next_unit() * total;

    let clip_ids: Vec<(i32, f64)> = runtime
        .state()
        .animation_entries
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
        runtime
            .state()
            .animation_entries
            .last()
            .map_or(-1, |entry| entry.clip_id),
    ))
}

/// Records that an alert response was sent for the current event.
fn set_send_response(runtime: &mut AiRuntime) -> Result<Value, BootstrapError> {
    runtime.state_mut().response_sent = true;

    Ok(int_value(0))
}
