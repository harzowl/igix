//! AIFunction_* intrinsic callbacks over one script host state.

use igix_qvm::BootstrapError;

use super::args::{float_value, int_value};
use super::host::{AiRuntime, AiRuntimeHost};
use super::setters::{AiFunctionSetters, AngleSetting, IntSetting, LengthSetting, ScriptSlotKind};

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
        runtime.set_length(args, LengthSetting::Primary)
    })?;
    registry.register_function("AIFunction_SetAlarmViewLength", |runtime, args| {
        runtime.set_length(args, LengthSetting::Alarm)
    })?;
    registry.register_function("AIFunction_SetViewAlpha", |runtime, args| {
        runtime.set_angle(args, AngleSetting::PrimaryAlpha)
    })?;
    registry.register_function("AIFunction_SetViewGamma", |runtime, args| {
        runtime.set_angle(args, AngleSetting::PrimaryGamma)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewLength", |runtime, args| {
        runtime.set_length(args, LengthSetting::Secondary)
    })?;
    registry.register_function("AIFunction_SetSecondaryAlarmViewLength", |runtime, args| {
        runtime.set_length(args, LengthSetting::SecondaryAlarm)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewAlpha", |runtime, args| {
        runtime.set_angle(args, AngleSetting::SecondaryAlpha)
    })?;
    registry.register_function("AIFunction_SetSecondaryViewGamma", |runtime, args| {
        runtime.set_angle(args, AngleSetting::SecondaryGamma)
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
        runtime.set_int(args, IntSetting::PriorityEvent)
    })?;
    registry.register_function("AIFunction_SetInvulnerability", |runtime, args| {
        runtime.set_int(args, IntSetting::Invulnerability)
    })?;
    registry.register_function("AIFunction_SetInstantDeath", |runtime, args| {
        runtime.set_int(args, IntSetting::InstantDeath)
    })?;
    registry.register_function("AIFunction_SetDeathAnimation", |runtime, args| {
        runtime.set_int(args, IntSetting::DeathAnimation)
    })?;
    registry.register_function("AIFunction_SetAlarmTriggerID", |runtime, args| {
        runtime.set_int(args, IntSetting::AlarmTriggerId)
    })?;
    registry.register_function("AIFunction_SetAlarmControlID", |runtime, args| {
        runtime.set_int(args, IntSetting::AlarmControlId)
    })?;
    registry.register_function("AIFunction_SetAlarmAccess", |runtime, args| {
        runtime.set_int(args, IntSetting::AlarmAccess)
    })?;
    registry.register_function("AIFunction_SetGunnerID", |runtime, args| {
        runtime.set_int(args, IntSetting::GunnerId)
    })?;
    registry.register_function("AIFunction_SetScriptIntegerValue", |runtime, args| {
        runtime.set_slot(args, ScriptSlotKind::Integer)
    })?;
    registry.register_function("AIFunction_SetScriptRealValue", |runtime, args| {
        runtime.set_slot(args, ScriptSlotKind::Real)
    })?;

    Ok(())
}

/// Registers script-visible state queries and animation helpers.
fn register_queries(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    register_state_queries(runtime)?;
    register_animation_queries(runtime)?;

    Ok(())
}

/// Registers script-visible alarm, gunner and slot state queries.
fn register_state_queries(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_function("AIFunction_DefaultHandler", |runtime, _args| {
        Ok(int_value(runtime.run_default_handler()))
    })?;
    registry.register_function("AIFunction_GetAlarmTriggerID", |runtime, _args| {
        Ok(int_value(runtime.state().alarm.alarm_trigger_id))
    })?;
    registry.register_function("AIFunction_GetAlarmControlID", |runtime, _args| {
        Ok(int_value(runtime.state().alarm.alarm_control_id))
    })?;
    registry.register_function("AIFunction_GetAlarmAccess", |runtime, _args| {
        Ok(int_value(runtime.state().alarm.alarm_access))
    })?;
    registry.register_function("AIFunction_GetGunnerID", |runtime, _args| {
        Ok(int_value(runtime.state().gunner.gunner_id))
    })?;
    registry.register_function("AIFunction_GetAlarmControlStatus", |runtime, _args| {
        Ok(int_value(runtime.state().alarm.alarm_control_status))
    })?;
    registry.register_function("AIFunction_GetGunnerStatus", |runtime, _args| {
        Ok(int_value(runtime.state().gunner.gunner_status))
    })?;
    registry.register_function("AIFunction_GetScriptIntegerValue", |runtime, args| {
        ScriptSlotKind::Integer.get(runtime, args)
    })?;

    Ok(())
}

/// Registers event, random and animation query helpers.
fn register_animation_queries(runtime: &mut AiRuntime) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_function("AIFunction_GetCurrentEventType", |runtime, _args| {
        Ok(int_value(runtime.state().core.current_event_type))
    })?;
    registry.register_function("AIFunction_IsEventBehind", |runtime, _args| {
        Ok(int_value(i32::from(runtime.state().event_is_behind())))
    })?;
    registry.register_function("AIFunction_GetScriptRealValue", |runtime, args| {
        ScriptSlotKind::Real.get(runtime, args)
    })?;
    registry.register_function("AIFunction_GetRandomValue", |runtime, args| {
        runtime.get_random_value(args)
    })?;
    registry.register_function("AIFunction_GetEventDistance", |runtime, _args| {
        Ok(float_value(runtime.state().event_distance_raw()))
    })?;
    registry.register_function("AIFunction_GetAlarmTriggerDistance", |runtime, _args| {
        runtime.get_alarm_trigger_distance()
    })?;
    registry.register_function("AIFunction_SetAnimationInterval", |runtime, args| {
        runtime.set_animation_interval(args)
    })?;
    registry.register_function("AIFunction_AddAnimationEntry", |runtime, args| {
        runtime.add_animation_entry(args)
    })?;
    registry.register_function("AIFunction_GetAnimationToPlay", |runtime, _args| {
        runtime.get_animation_to_play()
    })?;
    registry.register_function("AIFunction_SendResponse", |runtime, _args| {
        runtime.set_send_response()
    })?;

    Ok(())
}
