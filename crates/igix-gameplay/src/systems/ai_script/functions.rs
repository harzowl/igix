//! AIFunction_* intrinsic callbacks over one script host state.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::args::{arg_float, arg_int, float_value, int_value};
use super::host::{AiScriptHost, AnimationEntry, RAW_UNITS_PER_METRE};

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

/// Handles one known `AIFunction_*` callback or returns `None`.
pub(super) fn handle(
    name: &str,
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Option<Result<Value, BootstrapError>> {
    let result = match name {
        "AIFunction_DefaultHandler" => Ok(int_value(host.run_default_handler())),
        "AIFunction_RemoveAlarmActions" => Ok(int_value(1)),
        "AIFunction_SetViewLength" => set_length(host, arguments, LengthSetting::Primary),
        "AIFunction_SetAlarmViewLength" => set_length(host, arguments, LengthSetting::Alarm),
        "AIFunction_SetViewAlpha" => set_angle(host, arguments, AngleSetting::PrimaryAlpha),
        "AIFunction_SetViewGamma" => set_angle(host, arguments, AngleSetting::PrimaryGamma),
        "AIFunction_SetSecondaryViewLength" => {
            set_length(host, arguments, LengthSetting::Secondary)
        }
        "AIFunction_SetSecondaryAlarmViewLength" => {
            set_length(host, arguments, LengthSetting::SecondaryAlarm)
        }
        "AIFunction_SetSecondaryViewAlpha" => {
            set_angle(host, arguments, AngleSetting::SecondaryAlpha)
        }
        "AIFunction_SetSecondaryViewGamma" => {
            set_angle(host, arguments, AngleSetting::SecondaryGamma)
        }
        "AIFunction_SetEventPriority" => set_int(host, arguments, IntSetting::PriorityEvent),
        "AIFunction_SetInvulnerability" => set_int(host, arguments, IntSetting::Invulnerability),
        "AIFunction_SetInstantDeath" => set_int(host, arguments, IntSetting::InstantDeath),
        "AIFunction_SetDeathAnimation" => set_int(host, arguments, IntSetting::DeathAnimation),
        "AIFunction_SetAlarmTriggerID" => set_int(host, arguments, IntSetting::AlarmTriggerId),
        "AIFunction_SetAlarmControlID" => set_int(host, arguments, IntSetting::AlarmControlId),
        "AIFunction_SetAlarmAccess" => set_int(host, arguments, IntSetting::AlarmAccess),
        "AIFunction_SetGunnerID" => set_int(host, arguments, IntSetting::GunnerId),
        "AIFunction_SetScriptIntegerValue" => set_slot(host, arguments, ScriptSlotKind::Integer),
        "AIFunction_SetScriptRealValue" => set_slot(host, arguments, ScriptSlotKind::Real),
        "AIFunction_GetAlarmTriggerID" => Ok(int_value(host.alarm_trigger_id)),
        "AIFunction_GetAlarmControlID" => Ok(int_value(host.alarm_control_id)),
        "AIFunction_GetAlarmAccess" => Ok(int_value(host.alarm_access)),
        "AIFunction_GetGunnerID" => Ok(int_value(host.gunner_id)),
        "AIFunction_GetAlarmControlStatus" | "AIFunction_GetGunnerStatus" => Ok(int_value(0)),
        "AIFunction_GetScriptIntegerValue" => get_slot(ScriptSlotKind::Integer, host, arguments),
        "AIFunction_GetCurrentEventType" => Ok(int_value(host.current_event_type)),
        "AIFunction_IsEventBehind" => Ok(int_value(i32::from(host.event_is_behind()))),
        "AIFunction_GetScriptRealValue" => get_slot(ScriptSlotKind::Real, host, arguments),
        "AIFunction_GetRandomValue" => get_random_value(host, arguments),
        "AIFunction_GetEventDistance" => Ok(float_value(host.event_distance_raw())),
        "AIFunction_GetAlarmTriggerDistance" => get_alarm_trigger_distance(host),
        "AIFunction_SetAnimationInterval" => set_animation_interval(host, arguments),
        "AIFunction_AddAnimationEntry" => add_animation_entry(arguments, host),
        "AIFunction_GetAnimationToPlay" => get_animation_to_play(host),
        "AIFunction_SendResponse" => set_send_response(host),
        _ => return None,
    };

    Some(result)
}

/// Applies one integer setter selected by its setting kind.
fn set_int(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    setting: IntSetting,
) -> Result<Value, BootstrapError> {
    let value = arg_int(host, arguments, 0)?;

    match setting {
        IntSetting::AlarmTriggerId => host.alarm_trigger_id = value,
        IntSetting::AlarmControlId => host.alarm_control_id = value,
        IntSetting::AlarmAccess => host.alarm_access = value,
        IntSetting::GunnerId => host.gunner_id = value,
        IntSetting::DeathAnimation => host.death_animation = value,
        IntSetting::Invulnerability => host.invulnerability = value,
        IntSetting::InstantDeath => host.instant_death = value == 0,
        IntSetting::PriorityEvent => {
            host.event_priorities.insert(value);
        }
    }

    Ok(int_value(1))
}

/// Applies one vision length setter in raw units.
fn set_length(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    setting: LengthSetting,
) -> Result<Value, BootstrapError> {
    let raw = f64::from(arg_float(host, arguments, 0)?) * f64::from(RAW_UNITS_PER_METRE);

    match setting {
        LengthSetting::Primary => {
            host.view_length = raw;
            host.alarm_view_length = host.alarm_view_length.max(raw);
        }
        LengthSetting::Alarm => host.alarm_view_length = raw,
        LengthSetting::Secondary => {
            host.secondary_view_length = raw;
            host.secondary_alarm_view_length = host.secondary_alarm_view_length.max(raw);
        }
        LengthSetting::SecondaryAlarm => host.secondary_alarm_view_length = raw,
    }

    Ok(int_value(1))
}

/// Applies one vision angle setter converting degrees to radians.
fn set_angle(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    setting: AngleSetting,
) -> Result<Value, BootstrapError> {
    let radians = f64::from(arg_float(host, arguments, 0)?.to_radians());

    match setting {
        AngleSetting::PrimaryAlpha => host.view_alpha_radians = radians,
        AngleSetting::PrimaryGamma => host.view_gamma_radians = radians,
        AngleSetting::SecondaryAlpha => host.secondary_view_alpha_radians = radians,
        AngleSetting::SecondaryGamma => host.secondary_view_gamma_radians = radians,
    }

    Ok(int_value(1))
}

/// Stores one indexed script slot value.
fn set_slot(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    kind: ScriptSlotKind,
) -> Result<Value, BootstrapError> {
    let index = arg_int(host, arguments, 0)?;

    match kind {
        ScriptSlotKind::Integer => {
            let value = arg_int(host, arguments, 1)?;

            host.script_integers.insert(index, value);
        }
        ScriptSlotKind::Real => {
            let value = f64::from(arg_float(host, arguments, 1)?);

            host.script_reals.insert(index, value);
        }
    }

    Ok(int_value(1))
}

/// Reads one indexed script slot value, defaulting to zero.
fn get_slot(
    kind: ScriptSlotKind,
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let index = arg_int(host, arguments, 0)?;

    match kind {
        ScriptSlotKind::Integer => {
            let value = host
                .script_integers
                .get(&index)
                .copied()
                .unwrap_or_default();

            Ok(int_value(value))
        }
        ScriptSlotKind::Real => {
            let value = host.script_reals.get(&index).copied().unwrap_or_default();

            Ok(float_value(value))
        }
    }
}

/// Draws a uniform deterministic random value below the supplied maximum.
fn get_random_value(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let maximum = f64::from(arg_float(host, arguments, 0)?);
    let value = host.random.next_unit() * maximum;

    Ok(float_value(value))
}

/// Returns the alarm trigger distance or `-1` when no trigger is configured.
fn get_alarm_trigger_distance(host: &mut AiScriptHost) -> Result<Value, BootstrapError> {
    if host.alarm_trigger_id == -1 {
        return Ok(float_value(-1.0));
    }

    Ok(float_value(host.event_distance_raw()))
}

/// Evaluates dormant animation interval arguments and returns the callback count.
fn set_animation_interval(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let _minimum = arg_float(host, arguments, 0)?;
    let _maximum = arg_float(host, arguments, 1)?;

    Ok(int_value(2))
}

/// Appends one weighted animation selection entry up to the recovered cap.
fn add_animation_entry(
    arguments: &mut VmArguments<'_>,
    host: &mut AiScriptHost,
) -> Result<Value, BootstrapError> {
    let clip_id = arg_int(host, arguments, 0)?;
    let duration = f64::from(arg_float(host, arguments, 1)?);

    if host.animation_entries.len() < MAX_ANIMATION_ENTRIES {
        host.animation_entries
            .push(AnimationEntry { clip_id, duration });
    }

    Ok(int_value(2))
}

/// Selects one animation clip id by uniform or weighted deterministic roll.
fn get_animation_to_play(host: &mut AiScriptHost) -> Result<Value, BootstrapError> {
    let count = host.animation_entries.len();

    if count == 0 {
        return Ok(int_value(-1));
    }

    let total = host
        .animation_entries
        .iter()
        .map(|entry| entry.duration)
        .sum::<f64>();

    if total < WEIGHTED_TOTAL_THRESHOLD {
        let index = host.random.bounded(count as u32) as usize;

        return Ok(int_value(host.animation_entries[index].clip_id));
    }

    let mut remaining = host.random.next_unit() * total;

    for entry in &host.animation_entries {
        remaining -= entry.duration;

        if remaining <= 0.0 {
            return Ok(int_value(entry.clip_id));
        }
    }

    Ok(int_value(
        host.animation_entries
            .last()
            .map_or(-1, |entry| entry.clip_id),
    ))
}

/// Records that an alert response was sent for the current event.
fn set_send_response(host: &mut AiScriptHost) -> Result<Value, BootstrapError> {
    host.response_sent = true;

    Ok(int_value(0))
}
