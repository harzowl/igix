//! AIAction_* intrinsic parsing into typed action queue records.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::args::{arg_float, arg_int, arg_text, arg_ticks, int_value};
use super::host::AiScriptHost;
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

/// Shared shape selector for timed action callbacks.
#[derive(Clone, Copy)]
enum TimedAction {
    /// Fall-flat timed action.
    FallFlat,

    /// Stunned timed action.
    Stunned,
}

/// Handles one known `AIAction_*` callback or returns `None`.
pub(super) fn handle(
    host: &mut AiScriptHost,
    name: &str,
    arguments: &mut VmArguments<'_>,
) -> Option<Result<Value, BootstrapError>> {
    let result = match name {
        "AIAction_Patrol" => action_patrol(host, arguments),
        "AIAction_Combat" => action_extra(host, arguments, ExtraAction::Combat, 1),
        "AIAction_Dead" => action_extra(host, arguments, ExtraAction::Dead, 1),
        "AIAction_FallFlat" => action_timed(host, arguments, TimedAction::FallFlat),
        "AIAction_Activate" => action_activate(host, arguments),
        "AIAction_WalkToNode" => action_node(host, arguments, false),
        "AIAction_RunToNode" => action_node(host, arguments, true),
        "AIAction_FireAtNode" => action_fire(host, arguments, false),
        "AIAction_FireAtTask" => action_fire(host, arguments, true),
        "AIAction_PlayAnimation" => action_play_animation(host, arguments),
        "AIAction_PlaySound" => action_play_sound(host, arguments),
        "AIAction_MoveToEvent" => action_move_to_event(host, arguments),
        "AIAction_LookAtEvent" => action_look_at_event(host, arguments),
        "AIAction_Stunned" => action_timed(host, arguments, TimedAction::Stunned),
        "AIAction_KickGrenade" => action_extra(host, arguments, ExtraAction::KickGrenade, 1),
        "AIAction_RunPanicking" => action_run_panicking(host, arguments),
        "AIAction_Idle" => action_extra(host, arguments, ExtraAction::Idle, 1),
        "AIAction_SetCombat" => action_extra(host, arguments, ExtraAction::SetCombat, 1),
        _ => return None,
    };

    Some(result)
}

/// Parses `AIAction_Patrol(node, mode, extra)`.
fn action_patrol(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let node_id = arg_int(host, arguments, 0)?;
    let mode = arg_int(host, arguments, 1)?;
    let extra = arg_int(host, arguments, 2)?;

    host.actions.push(AiAction::Patrol {
        node_id,
        mode,
        extra,
    });

    Ok(int_value(3))
}

/// Parses one one-extra action callback selected by its variant kind.
fn action_extra(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    kind: ExtraAction,
    result: i32,
) -> Result<Value, BootstrapError> {
    let extra = arg_int(host, arguments, 0)?;
    let action = match kind {
        ExtraAction::Combat => AiAction::Combat { extra },
        ExtraAction::Dead => AiAction::Dead { extra },
        ExtraAction::Idle => AiAction::Idle { extra },
        ExtraAction::SetCombat => AiAction::SetCombat { extra },
        ExtraAction::KickGrenade => AiAction::KickGrenade { extra },
    };

    host.actions.push(action);

    Ok(int_value(result))
}

/// Parses one timed action callback selected by its variant kind.
fn action_timed(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    kind: TimedAction,
) -> Result<Value, BootstrapError> {
    let duration_seconds = arg_float(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;
    let action = match kind {
        TimedAction::FallFlat => AiAction::FallFlat {
            duration_seconds,
            extra,
        },
        TimedAction::Stunned => AiAction::Stunned {
            duration_seconds,
            extra,
        },
    };

    host.actions.push(action);

    Ok(int_value(2))
}

/// Parses `AIAction_Activate(task, run_mode, extra)`.
fn action_activate(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let task_id = arg_int(host, arguments, 0)?;
    let run_mode = arg_int(host, arguments, 1)?;
    let extra = arg_int(host, arguments, 2)?;

    host.actions.push(AiAction::Activate {
        task_id,
        run_mode,
        extra,
    });

    Ok(int_value(3))
}

/// Parses `AIAction_WalkToNode` or `AIAction_RunToNode`.
fn action_node(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    run: bool,
) -> Result<Value, BootstrapError> {
    let node_id = arg_int(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;

    host.actions.push(AiAction::MoveToNode {
        node_id,
        run,
        extra,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_FireAtNode` or `AIAction_FireAtTask`.
fn action_fire(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
    at_task: bool,
) -> Result<Value, BootstrapError> {
    let target_value = arg_int(host, arguments, 0)?;
    let aim_ticks = arg_ticks(host, arguments, 1)?;
    let fire_ticks = arg_ticks(host, arguments, 2)?;
    let flags = arg_int(host, arguments, 3)?;
    let extra = arg_int(host, arguments, 4)?;
    let target = if at_task {
        AiActionTarget::Task {
            task_id: target_value,
        }
    } else {
        AiActionTarget::Node {
            node_id: target_value,
        }
    };

    host.actions.push(AiAction::FireAt {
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
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let clip_id = arg_int(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;

    host.actions
        .push(AiAction::PlayAnimation { clip_id, extra });

    Ok(int_value(2))
}

/// Parses `AIAction_PlaySound(name, global, extra)`.
fn action_play_sound(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let sound = arg_text(host, arguments, 0)?;
    let global = arg_int(host, arguments, 1)?;
    let extra = arg_int(host, arguments, 2)?;

    host.actions.push(AiAction::PlaySound {
        sound,
        global,
        extra,
    });

    Ok(int_value(3))
}

/// Parses `AIAction_MoveToEvent(run_mode, extra)`.
fn action_move_to_event(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let run_mode = arg_int(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;

    host.actions.push(AiAction::MoveToEvent {
        run_mode,
        extra,
        event_position: host.event_position,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_LookAtEvent(angle, extra)`.
fn action_look_at_event(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let angle_seconds = arg_float(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;

    host.actions.push(AiAction::LookAtEvent {
        angle_seconds,
        extra,
        event_position: host.event_position,
    });

    Ok(int_value(2))
}

/// Parses `AIAction_RunPanicking(threshold, extra)`.
fn action_run_panicking(
    host: &mut AiScriptHost,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let threshold = arg_float(host, arguments, 0)?;
    let extra = arg_int(host, arguments, 1)?;

    host.actions.push(AiAction::RunPanicking {
        threshold,
        extra,
        event_position: host.event_position,
    });

    Ok(int_value(2))
}
