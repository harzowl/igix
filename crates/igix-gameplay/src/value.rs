//! Typed value snapshot preserving raw script values and expression strings.

use igix_qvm::Value;

use crate::error::GameplayError;

/// Typed value preserved from a QVM callback or mission task record.
#[derive(Debug, Clone, PartialEq)]
pub enum DataValue {
    /// Signed 32-bit integer value.
    Int {
        /// Stored integer payload.
        value: i32,
    },

    /// IEEE-754 float value.
    Float {
        /// Stored float payload.
        value: f32,
    },

    /// Boolean value resolved from `TRUE`/`FALSE` symbols or 0/1 integers.
    Bool {
        /// Stored truth value.
        value: bool,
    },

    /// Script string or expression-source text.
    Text {
        /// Stored text payload.
        value: String,
    },

    /// Script identifier or constant symbol name.
    Symbol {
        /// Symbol name without quotes.
        name: String,
    },

    /// Unit value used for nested callback argument placeholders.
    Unit,
}

impl DataValue {
    /// Converts one QVM runtime value into its typed data snapshot.
    #[must_use]
    pub fn from_qvm(value: &Value) -> Self {
        match value {
            Value::Int { value } => Self::Int { value: *value },
            Value::Float { value } => Self::Float { value: *value },
            Value::Bool { value } => Self::Bool { value: *value },
            Value::String { text } => Self::Text {
                value: text.clone(),
            },
            Value::Identifier { name } if name.eq_ignore_ascii_case("TRUE") => {
                Self::Bool { value: true }
            }
            Value::Identifier { name } if name.eq_ignore_ascii_case("FALSE") => {
                Self::Bool { value: false }
            }
            Value::Identifier { name } => Self::Symbol { name: name.clone() },
            Value::Unit => Self::Unit,
        }
    }

    /// Returns a short kind label for diagnostics.
    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Symbol { .. } => "symbol",
            Self::Text { .. } => "text",
            Self::Bool { .. } => "bool",
            Self::Float { .. } => "float",
            Self::Int { .. } => "int",
        }
    }

    /// Converts this snapshot into an integer when numeric or boolean.
    #[must_use]
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Int { value } => Some(*value),
            Self::Float { value } if value.fract() == 0.0 => Some(*value as i32),
            Self::Bool { value } => Some(i32::from(*value)),
            _ => None,
        }
    }

    /// Converts this snapshot into a finite float when numeric or boolean.
    #[must_use]
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::Int { value } => Some(*value as f32),
            Self::Float { value } if value.is_finite() => Some(*value),
            Self::Bool { value } => Some(f32::from(u8::from(*value))),
            _ => None,
        }
    }

    /// Returns this snapshot as text when it carries a string.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text { value } => Some(value),
            _ => None,
        }
    }

    /// Returns this snapshot as a symbol when it carries an identifier.
    #[must_use]
    pub fn as_symbol(&self) -> Option<&str> {
        match self {
            Self::Symbol { name } => Some(name),
            _ => None,
        }
    }
}

/// Builds one invalid-value error for a gameplay callback field.
pub(crate) fn invalid_value(
    input: &str,
    offset: usize,
    context: &str,
    expected: &str,
    actual: &DataValue,
) -> GameplayError {
    GameplayError::at(
        crate::error::GameplayErrorKind::InvalidValue,
        input,
        offset,
        format!(
            "{context}: expected {expected}, found {}",
            actual.kind_name()
        ),
    )
}

/// Extracts one required data value from an argument slice with diagnostics.
pub(crate) fn required_arg<'a>(
    values: &'a [DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<&'a DataValue, GameplayError> {
    values.get(index).ok_or_else(|| {
        GameplayError::at(
            crate::error::GameplayErrorKind::MalformedCallback,
            input,
            offset,
            format!("{context} missing argument {index}"),
        )
    })
}

/// Converts all recorded callback arguments into typed data values.
pub(crate) fn call_values(call: &igix_qvm::RecordedCall) -> Vec<DataValue> {
    call.arguments.iter().map(DataValue::from_qvm).collect()
}

/// Reads one required string argument at an index.
pub(crate) fn arg_text(
    values: &[DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<String, GameplayError> {
    let value = required_arg(values, index, input, offset, context)?;

    match value {
        DataValue::Text { value } => Ok(value.clone()),
        other => Err(invalid_value(input, offset, context, "string", other)),
    }
}

/// Reads one required integer argument at an index.
pub(crate) fn arg_int(
    values: &[DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<i32, GameplayError> {
    let value = required_arg(values, index, input, offset, context)?;

    value
        .as_i32()
        .ok_or_else(|| invalid_value(input, offset, context, "integer", value))
}

/// Reads one required finite float argument at an index.
pub(crate) fn arg_float(
    values: &[DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<f32, GameplayError> {
    let value = required_arg(values, index, input, offset, context)?;

    value
        .as_f32()
        .ok_or_else(|| invalid_value(input, offset, context, "finite number", value))
}

/// Reads one required boolean argument at an index.
pub(crate) fn arg_bool(
    values: &[DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<bool, GameplayError> {
    let value = required_arg(values, index, input, offset, context)?;

    match value {
        DataValue::Bool { value } => Ok(*value),
        DataValue::Int { value } if *value == 0 || *value == 1 => Ok(*value == 1),
        other => Err(invalid_value(
            input,
            offset,
            context,
            "TRUE/FALSE or 0/1",
            other,
        )),
    }
}

/// Reads one integer argument that may be a script symbol resolved by `lookup`.
pub(crate) fn arg_resolved_int(
    arguments: &[DataValue],
    position: usize,
    symbol_table: &std::collections::HashMap<String, i32>,
    source: &str,
    pc: usize,
    label: &str,
) -> Result<i32, GameplayError> {
    let value = required_arg(arguments, position, source, pc, label)?;

    if let Some(number) = value.as_i32() {
        return Ok(number);
    }

    if let Some(name) = value.as_symbol()
        && let Some(number) = symbol_table.get(name)
    {
        return Ok(*number);
    }

    Err(invalid_value(
        source,
        pc,
        label,
        "integer or known script symbol",
        value,
    ))
}

/// Validates one byte-sized colour channel argument.
pub(crate) fn arg_byte(
    values: &[DataValue],
    index: usize,
    input: &str,
    offset: usize,
    context: &str,
) -> Result<u8, GameplayError> {
    let value = arg_int(values, index, input, offset, context)?;

    u8::try_from(value).map_err(|_| {
        GameplayError::at(
            crate::error::GameplayErrorKind::InvalidValue,
            input,
            offset,
            format!("{context}: byte {value} is outside 0..=255"),
        )
    })
}

/// Builds one malformed-callback error for an invalid argument count.
pub(crate) fn malformed(input: &str, offset: usize, reason: impl Into<String>) -> GameplayError {
    GameplayError::at(
        crate::error::GameplayErrorKind::MalformedCallback,
        input,
        offset,
        reason,
    )
}
