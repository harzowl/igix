//! Typed conversion helpers and shared mission field value structs.

use igix_qvm::{RecordedCall, Value};

use crate::error::{MissionError, MissionErrorKind};

/// Raw model/world position triple from an `ObjectPos` field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectPosition {
    /// Raw X coordinate.
    pub x: f32,

    /// Raw Y coordinate.
    pub y: f32,

    /// Raw Z coordinate.
    pub z: f32,
}

/// Three raw orientation angle values from a `Real32x9` field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrientationAngles {
    /// First stored angle value.
    pub first: f32,

    /// Second stored angle value.
    pub second: f32,

    /// Third stored angle value.
    pub third: f32,
}

impl OrientationAngles {
    /// Creates a zeroed raw orientation.
    #[must_use]
    pub const fn zero() -> Self {
        Self::yaw(0.0)
    }

    /// Creates a raw orientation with only the vertical gamma/yaw angle.
    #[must_use]
    pub const fn yaw(third: f32) -> Self {
        Self {
            first: 0.0,
            second: 0.0,
            third,
        }
    }
}

/// Three-channel real colour from an `RGB` field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorRgb {
    /// Red channel in script order.
    pub red: f32,

    /// Green channel in script order.
    pub green: f32,

    /// Blue channel in script order.
    pub blue: f32,
}

/// Common raw-task location metadata carried by every typed projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskHeader {
    /// Index into `MissionData::raw_tasks`.
    pub raw_task_index: usize,

    /// Raw first Task_New integer argument.
    pub task_id: i32,

    /// Task instance script name argument.
    pub script_name: String,
}

/// Converts one generic runtime value into a string.
pub(crate) fn value_string(
    value: &Value,
    script: &str,
    pc: usize,
    context: &str,
) -> Result<String, MissionError> {
    match value {
        Value::String { text } => Ok(text.clone()),
        other => Err(value_error(script, pc, context, "string", other)),
    }
}

/// Converts one generic runtime value into a signed integer.
pub(crate) fn value_int(
    value: &Value,
    script: &str,
    pc: usize,
    context: &str,
) -> Result<i32, MissionError> {
    match value {
        Value::Int { value } => Ok(*value),
        other => Err(value_error(script, pc, context, "int", other)),
    }
}

/// Converts one integer or float runtime value into a finite float.
pub(crate) fn value_float(
    value: &Value,
    script: &str,
    pc: usize,
    context: &str,
) -> Result<f32, MissionError> {
    let converted = match value {
        Value::Int { value } => *value as f32,
        Value::Float { value } if value.is_finite() => *value,
        other => return Err(value_error(script, pc, context, "finite number", other)),
    };

    Ok(converted)
}

/// Converts a `TRUE`/`FALSE` identifier symbol into a boolean.
pub(crate) fn value_bool(
    value: &Value,
    script: &str,
    pc: usize,
    context: &str,
) -> Result<bool, MissionError> {
    match value {
        Value::Identifier { name } if name.eq_ignore_ascii_case("TRUE") => Ok(true),
        Value::Identifier { name } if name.eq_ignore_ascii_case("FALSE") => Ok(false),
        other => Err(value_error(script, pc, context, "TRUE/FALSE symbol", other)),
    }
}

/// Builds a type-mismatch error with field context and actual kind.
fn value_error(
    script: &str,
    pc: usize,
    context: &str,
    expected: &str,
    actual: &Value,
) -> MissionError {
    MissionError::at(
        MissionErrorKind::InvalidValue,
        script,
        pc,
        format!(
            "{context}: expected {expected}, found {}",
            actual.kind_name()
        ),
    )
}

/// Creates a cursor reader over a validated Task_New payload after its header.
pub(crate) fn task_reader<'a>(call: &'a RecordedCall, type_name: &'a str) -> FieldReader<'a> {
    FieldReader::new(&call.script, call.pc, type_name, &call.arguments[3..])
}

/// Cursor-based field decoder over flattened Task_New field values.
pub(crate) struct FieldReader<'a> {
    /// Script path copied from the owning call.
    script: &'a str,

    /// Call PC copied from the owning call.
    pc: usize,

    /// Task type name used in field diagnostics.
    type_name: &'a str,

    /// Flattened field values after task id, type and script name.
    values: &'a [Value],

    /// Next unconsumed field value index.
    cursor: usize,
}

impl<'a> FieldReader<'a> {
    /// Creates a reader starting at the first flattenable field value.
    pub(crate) fn new(script: &'a str, pc: usize, type_name: &'a str, values: &'a [Value]) -> Self {
        Self {
            script,
            pc,
            type_name,
            values,
            cursor: 0,
        }
    }

    /// Reads the next value or fails with a missing-field diagnostic.
    fn next(&mut self, field: &str) -> Result<&'a Value, MissionError> {
        let value = self.values.get(self.cursor).ok_or_else(|| {
            MissionError::at(
                MissionErrorKind::MalformedCallback,
                self.script,
                self.pc,
                format!("{} fields end before '{field}'", self.type_name),
            )
        })?;

        self.cursor += 1;

        Ok(value)
    }

    /// Returns a context label for one schema field.
    fn label(&self, field: &str) -> String {
        format!("{}.{field}", self.type_name)
    }

    /// Advances past one field without decoding its value.
    pub(crate) fn skip(&mut self, field: &str) -> Result<(), MissionError> {
        self.next(field)?;

        Ok(())
    }

    /// Reads one required string field.
    pub(crate) fn string(&mut self, field: &str) -> Result<String, MissionError> {
        let value = self.next(field)?;
        let label = self.label(field);

        value_string(value, self.script, self.pc, &label)
    }

    /// Reads one required integer field.
    pub(crate) fn int(&mut self, field: &str) -> Result<i32, MissionError> {
        let value = self.next(field)?;
        let label = self.label(field);

        value_int(value, self.script, self.pc, &label)
    }

    /// Reads one required numeric field as a finite float.
    pub(crate) fn float(&mut self, field: &str) -> Result<f32, MissionError> {
        let value = self.next(field)?;
        let label = self.label(field);

        value_float(value, self.script, self.pc, &label)
    }

    /// Reads one required boolean symbol field.
    pub(crate) fn bool(&mut self, field: &str) -> Result<bool, MissionError> {
        let value = self.next(field)?;
        let label = self.label(field);

        value_bool(value, self.script, self.pc, &label)
    }

    /// Reads a three-component `RGB` colour field.
    pub(crate) fn color(&mut self, field: &str) -> Result<ColorRgb, MissionError> {
        let red = self.float(field)?;
        let green = self.float(field)?;
        let blue = self.float(field)?;

        Ok(ColorRgb { red, green, blue })
    }

    /// Reads a three-component `ObjectPos` position field.
    pub(crate) fn position(&mut self, field: &str) -> Result<ObjectPosition, MissionError> {
        let x = self.float(field)?;
        let y = self.float(field)?;
        let z = self.float(field)?;

        Ok(ObjectPosition { x, y, z })
    }

    /// Reads a three-angle `Real32x9` orientation field.
    pub(crate) fn orientation(&mut self, field: &str) -> Result<OrientationAngles, MissionError> {
        let first = self.float(field)?;
        let second = self.float(field)?;
        let third = self.float(field)?;

        Ok(OrientationAngles {
            first,
            second,
            third,
        })
    }
}
