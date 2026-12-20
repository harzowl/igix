//! Lazy QVM callback argument evaluation and scalar conversion helpers.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::host::AiRuntime;

/// One 30 Hz tick per second conversion used by scripted timing arguments.
const TICKS_PER_SECOND: f32 = 30.0;

/// Reads and resolves one argument value by index.
pub(super) fn arg_value(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    index: usize,
) -> Result<Value, BootstrapError> {
    let value = arguments.evaluate(runtime, index)?;

    Ok(match value {
        Value::Identifier { name } => runtime
            .symbol_value(&name)
            .unwrap_or(Value::Int { value: 0 }),
        other => other,
    })
}

/// Reads one argument as an integer.
pub(super) fn arg_int(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    index: usize,
) -> Result<i32, BootstrapError> {
    let value = arg_value(runtime, arguments, index)?;

    Ok(value_to_int(runtime, value))
}

/// Reads one argument as a float.
pub(super) fn arg_float(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    index: usize,
) -> Result<f32, BootstrapError> {
    let value = arg_value(runtime, arguments, index)?;

    Ok(value_to_float(runtime, value))
}

/// Reads one argument as text.
pub(super) fn arg_text(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    index: usize,
) -> Result<String, BootstrapError> {
    let value = arg_value(runtime, arguments, index)?;

    Ok(value_to_text(value))
}

/// Reads a real-valued timing argument and converts it to rounded 30 Hz ticks.
pub(super) fn arg_ticks(
    runtime: &mut AiRuntime,
    arguments: &mut VmArguments<'_>,
    index: usize,
) -> Result<i32, BootstrapError> {
    let seconds = arg_float(runtime, arguments, index)?;

    Ok((seconds * TICKS_PER_SECOND).round() as i32)
}

/// Converts one already-evaluated value to an integer.
pub(super) fn value_to_int(runtime: &AiRuntime, value: Value) -> i32 {
    match value {
        Value::Int { value } => value,
        Value::Float { value } => value.round() as i32,
        Value::Bool { value } => i32::from(value),
        Value::String { text } => text.parse().unwrap_or_default(),
        Value::Identifier { name } => value_to_int(
            runtime,
            runtime
                .symbol_value(&name)
                .unwrap_or(Value::Int { value: 0 }),
        ),
        Value::Unit => 0,
    }
}

/// Converts one already-evaluated value to a float.
pub(super) fn value_to_float(runtime: &AiRuntime, value: Value) -> f32 {
    match value {
        Value::Int { value } => value as f32,
        Value::Float { value } => value,
        Value::Bool { value } => f32::from(u8::from(value)),
        Value::String { text } => text.parse().unwrap_or_default(),
        Value::Identifier { name } => value_to_float(
            runtime,
            runtime
                .symbol_value(&name)
                .unwrap_or(Value::Int { value: 0 }),
        ),
        Value::Unit => 0.0,
    }
}

/// Converts one already-evaluated value to text.
pub(super) fn value_to_text(value: Value) -> String {
    match value {
        Value::String { text } => text,
        Value::Identifier { name } => name,
        _ => String::new(),
    }
}

/// Builds an integer callback return value.
pub(super) fn int_value(value: i32) -> Value {
    Value::Int { value }
}

/// Builds a float callback return value preserving integer rounding fallback.
pub(super) fn float_value(value: f64) -> Value {
    Value::Float {
        value: value as f32,
    }
}
