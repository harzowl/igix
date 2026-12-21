//! Lazy QVM callback argument evaluation and scalar conversion helpers.

use igix_qvm::{BootstrapError, Value, VmArguments};

use super::host::AiRuntime;

/// One 30 Hz tick per second conversion used by scripted timing arguments.
const TICKS_PER_SECOND: f32 = 30.0;

/// Callback argument evaluation and value conversion operations on AI runtimes.
pub(super) trait AiRuntimeArgs {
    /// Reads and resolves one argument value by index.
    fn arg_value(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<Value, BootstrapError>;

    /// Reads one argument as an integer.
    fn arg_int(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<i32, BootstrapError>;

    /// Reads one argument as a float.
    fn arg_float(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<f32, BootstrapError>;

    /// Reads one argument as text.
    fn arg_text(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<String, BootstrapError>;

    /// Reads a real-valued timing argument and converts it to rounded 30 Hz ticks.
    fn arg_ticks(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<i32, BootstrapError>;

    /// Converts one already-evaluated value to an integer.
    fn value_to_int(&self, value: Value) -> i32;

    /// Converts one already-evaluated value to a float.
    fn value_to_float(&self, value: Value) -> f32;
}

impl AiRuntimeArgs for AiRuntime {
    fn arg_value(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<Value, BootstrapError> {
        let value = arguments.evaluate(self, index)?;

        Ok(match value {
            Value::Identifier { name } => self.symbol_value(&name).unwrap_or(Value::int(0)),
            other => other,
        })
    }

    fn arg_int(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<i32, BootstrapError> {
        let value = self.arg_value(arguments, index)?;

        Ok(self.value_to_int(value))
    }

    fn arg_float(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<f32, BootstrapError> {
        let value = self.arg_value(arguments, index)?;

        Ok(self.value_to_float(value))
    }

    fn arg_text(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<String, BootstrapError> {
        let value = self.arg_value(arguments, index)?;

        Ok(value_to_text(value))
    }

    fn arg_ticks(
        &mut self,
        arguments: &mut VmArguments<'_>,
        index: usize,
    ) -> Result<i32, BootstrapError> {
        let seconds = self.arg_float(arguments, index)?;

        Ok((seconds * TICKS_PER_SECOND).round() as i32)
    }

    fn value_to_int(&self, value: Value) -> i32 {
        match value {
            Value::Int { value } => value,
            Value::Float { value } => value.round() as i32,
            Value::Bool { value } => i32::from(value),
            Value::String { text } => text.parse().unwrap_or_default(),
            Value::Identifier { name } => {
                self.value_to_int(self.symbol_value(&name).unwrap_or(Value::int(0)))
            }
            Value::Unit => 0,
        }
    }

    fn value_to_float(&self, value: Value) -> f32 {
        match value {
            Value::Int { value } => value as f32,
            Value::Float { value } => value,
            Value::Bool { value } => f32::from(u8::from(value)),
            Value::String { text } => text.parse().unwrap_or_default(),
            Value::Identifier { name } => {
                self.value_to_float(self.symbol_value(&name).unwrap_or(Value::int(0)))
            }
            Value::Unit => 0.0,
        }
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
