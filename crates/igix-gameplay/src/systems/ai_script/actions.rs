//! AIAction_* intrinsic parsing into typed action queue records.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::args::{AiRuntimeArgs, int_value};
use super::host::AiRuntime;
use super::types::{AiAction, AiActionTarget};

/// Shared shape selector for one-extra action callbacks.
#[derive(Clone, Copy)]
enum ExtraAction {
    /// Combat action variant.
    Combat,

    /// Dead action variant.
    Dead,

    /// Idle action variant.
    Idle,

    /// Set-combat action variant.
    SetCombat,

    /// Kick-grenade action variant.
    KickGrenade,
}

/// Binds native `AIAction_*` callbacks onto an AI runtime.
pub(super) trait AiActionBindings {
    /// Registers all native `AIAction_*` callbacks on the AI runtime registry.
    fn register_ai_actions(&mut self) -> Result<(), BootstrapError>;
}

impl AiActionBindings for AiRuntime {
    fn register_ai_actions(&mut self) -> Result<(), BootstrapError> {
        let registry = self.registry_mut();

        registry.register_function("AIAction_Patrol", action_patrol)?;
        registry.register_function("AIAction_Combat", |runtime, args| {
            action_extra(runtime, args, ExtraAction::Combat, 1)
        })?;
        registry.register_function("AIAction_Dead", |runtime, args| {
            action_extra(runtime, args, ExtraAction::Dead, 1)
        })?;
        registry.register_function("AIAction_FallFlat", action_fall_flat)?;
        registry.register_function("AIAction_Activate", action_activate)?;
        registry.register_function("AIAction_WalkToNode", |runtime, args| {
            action_node(runtime, args, false)
        })?;
        registry.register_function("AIAction_RunToNode", |runtime, args| {
            action_node(runtime, args, true)
        })?;
        registry.register_function("AIAction_FireAtNode", |runtime, args| {
            action_fire(runtime, args, false)
        })?;
        registry.register_function("AIAction_FireAtTask", |runtime, args| {
            action_fire(runtime, args, true)
        })?;
        registry.register_function("AIAction_PlayAnimation", action_play_animation)?;
        registry.register_function("AIAction_PlaySound", action_play_sound)?;
        registry.register_function("AIAction_MoveToEvent", action_move_to_event)?;
        registry.register_function("AIAction_LookAtEvent", action_look_at_event)?;
        registry.register_function("AIAction_Stunned", action_stunned)?;
        registry.register_function("AIAction_KickGrenade", |runtime, args| {
            action_extra(runtime, args, ExtraAction::KickGrenade, 1)
        })?;
        registry.register_function("AIAction_RunPanicking", action_run_panicking)?;
        registry.register_function("AIAction_Idle", |runtime, args| {
            action_extra(runtime, args, ExtraAction::Idle, 1)
        })?;
        registry.register_function("AIAction_SetCombat", |runtime, args| {
            action_extra(runtime, args, ExtraAction::SetCombat, 1)
        })?;

        Ok(())
    }
}

/// Parses `AIAction_Patrol(node, mode, extra)`.
fn action_patrol(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let node_id = runtime.arg_int(arguments, 0)?;
    let mode = runtime.arg_int(arguments, 1)?;
    let extra = runtime.arg_int(arguments, 2)?;

    runtime.state_mut().core.actions.push(AiAction::Patrol {
        node_id,
        mode,
        extra,
    });

    Ok(int_value(3))
}

/// Parses one one-extra action callback selected by its variant kind.
fn action_extra(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    kind: ExtraAction,
    result: i32,
) -> Result<Value, BootstrapError> {
    let extra = runtime.arg_int(arguments, 0)?;
    let action = match kind {
        ExtraAction::Combat => AiAction::Combat { extra },
        ExtraAction::Dead => AiAction::Dead { extra },
        ExtraAction::Idle => AiAction::Idle { extra },
        ExtraAction::SetCombat => AiAction::SetCombat { extra },
        ExtraAction::KickGrenade => AiAction::KickGrenade { extra },
    };

    runtime.state_mut().core.actions.push(action);

    Ok(int_value(result))
}

/// Parses one duration-and-extra callback into a queued action.
fn action_timed(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    build: impl FnOnce(f32, i32) -> AiAction,
) -> Result<Value, BootstrapError> {
    let duration_seconds = runtime.arg_float(arguments, 0)?;
    let extra = runtime.arg_int(arguments, 1)?;

    runtime
        .state_mut()
        .core
        .actions
        .push(build(duration_seconds, extra));

    Ok(int_value(2))
}

/// Parses `AIAction_Stunned(duration, extra)`.
fn action_stunned(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    action_timed(runtime, arguments, |duration_seconds, extra| {
        AiAction::Stunned {
            duration_seconds,
            extra,
        }
    })
}

/// Parses `AIAction_FallFlat(duration, extra)`.
fn action_fall_flat(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let event_position = runtime.state().event_position;

    action_timed(runtime, arguments, |duration_seconds, extra| {
        AiAction::FallFlat {
            duration_seconds,
            extra,
            event_position,
        }
    })
}

/// Parses `AIAction_Activate(task, run_mode, extra)`.
fn action_activate(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let task_id = runtime.arg_int(arguments, 0)?;
    let run_mode = runtime.arg_int(arguments, 1)?;
    let extra = runtime.arg_int(arguments, 2)?;

    runtime.state_mut().core.actions.push(AiAction::Activate {
        task_id,
        run_mode,
        extra,
    });

    Ok(int_value(3))
}

/// Parses `AIAction_WalkToNode` or `AIAction_RunToNode`.
fn action_node(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    run: bool,
) -> Result<Value, BootstrapError> {
    let node_id = runtime.arg_int(arguments, 0)?;
    let extra = runtime.arg_int(arguments, 1)?;

    runtime.state_mut().core.actions.push(AiAction::MoveToNode {
        node_id,
        run,
        extra,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_FireAtNode` or `AIAction_FireAtTask`.
fn action_fire(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    at_task: bool,
) -> Result<Value, BootstrapError> {
    let target_value = runtime.arg_int(arguments, 0)?;
    let aim_ticks = runtime.arg_ticks(arguments, 1)?;
    let fire_ticks = runtime.arg_ticks(arguments, 2)?;
    let flags = runtime.arg_int(arguments, 3)?;
    let extra = runtime.arg_int(arguments, 4)?;
    let target = if at_task {
        AiActionTarget::Task {
            task_id: target_value,
        }
    } else {
        AiActionTarget::Node {
            node_id: target_value,
        }
    };

    runtime.state_mut().core.actions.push(AiAction::FireAt {
        target,
        aim_ticks,
        fire_ticks,
        flags,
        extra,
    });

    Ok(int_value(5))
}

/// Parses `AIAction_PlayAnimation(clip, extra)`.
fn action_play_animation(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let (clip_id, extra) = (
        runtime.arg_int(arguments, 0)?,
        runtime.arg_int(arguments, 1)?,
    );

    runtime
        .state_mut()
        .core
        .actions
        .push(AiAction::PlayAnimation { clip_id, extra });

    Ok(int_value(2))
}

/// Parses `AIAction_PlaySound(name, global, extra)`.
fn action_play_sound(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let sound = runtime.arg_text(arguments, 0)?;
    let global = runtime.arg_int(arguments, 1)?;
    let extra = runtime.arg_int(arguments, 2)?;

    runtime.state_mut().core.actions.push(AiAction::PlaySound {
        sound,
        global,
        extra,
    });

    Ok(int_value(3))
}

/// Parses `AIAction_MoveToEvent(run_mode, extra)`.
fn action_move_to_event(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let run_mode = runtime.arg_int(arguments, 0)?;
    let extra = runtime.arg_int(arguments, 1)?;

    push_event_action(runtime, |event_position| AiAction::MoveToEvent {
        run_mode,
        extra,
        event_position,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_LookAtEvent(angle, extra)`.
fn action_look_at_event(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let angle_seconds = runtime.arg_float(arguments, 0)?;
    let extra = runtime.arg_int(arguments, 1)?;

    push_event_action(runtime, |event_position| AiAction::LookAtEvent {
        angle_seconds,
        extra,
        event_position,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_RunPanicking(threshold, extra)`.
fn action_run_panicking(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let threshold = runtime.arg_float(arguments, 0)?;
    let extra = runtime.arg_int(arguments, 1)?;

    push_event_action(runtime, |event_position| AiAction::RunPanicking {
        threshold,
        extra,
        event_position,
    });

    Ok(int_value(2))
}

/// Queues one action carrying the current event position.
fn push_event_action(
    runtime: &mut AiRuntime,
    build: impl FnOnce(crate::player::WorldVector) -> AiAction,
) {
    let event_position = runtime.state().event_position;

    runtime.state_mut().core.actions.push(build(event_position));
}
