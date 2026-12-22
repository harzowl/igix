//! Sequential callback argument reader with field-labelled diagnostics.

use crate::value::{DataValue, arg_bool, arg_byte, arg_float, arg_int, arg_text};

use super::types::TaskTypeRef;

/// Cursor over one callback argument list with reusable field labels.
pub(crate) struct ArgumentReader<'a> {
    /// Converted raw callback arguments.
    values: &'a [DataValue],

    /// Converted arguments with registered script symbols resolved.
    resolved: &'a [DataValue],

    /// Logical script path used in diagnostics.
    input: &'a str,

    /// Callback code offset used in diagnostics.
    offset: usize,

    /// Task or callback label prefixed to field names.
    context: &'a str,

    /// Next unconsumed argument index.
    cursor: usize,
}

impl<'a> ArgumentReader<'a> {
    /// Creates a reader positioned at an explicit starting argument index.
    pub(crate) fn with_resolved(
        values: &'a [DataValue],
        resolved: &'a [DataValue],
        input: &'a str,
        offset: usize,
        context: &'a str,
        start: usize,
    ) -> Self {
        Self {
            values,
            resolved,
            input,
            offset,
            context,
            cursor: start,
        }
    }

    /// Reads one text argument for a named field.
    pub(crate) fn text(&mut self, field: &str) -> Result<String, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);

        self.cursor += 1;

        arg_text(self.values, index, self.input, self.offset, &label)
    }

    /// Reads one integer argument for a named field.
    pub(crate) fn int(&mut self, field: &str) -> Result<i32, crate::GameplayError> {
        self.read_int(field, false)
    }

    /// Reads one integer argument with prior registered symbols resolved.
    pub(crate) fn resolved_int(&mut self, field: &str) -> Result<i32, crate::GameplayError> {
        self.read_int(field, true)
    }

    /// Reads one integer from raw or symbol-resolved argument values.
    fn read_int(&mut self, field: &str, resolved: bool) -> Result<i32, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);
        let values = if resolved { self.resolved } else { self.values };

        self.cursor += 1;

        arg_int(values, index, self.input, self.offset, &label)
    }

    /// Reads one finite float argument for a named field.
    pub(crate) fn float(&mut self, field: &str) -> Result<f32, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);

        self.cursor += 1;

        arg_float(self.values, index, self.input, self.offset, &label)
    }

    /// Reads one boolean argument for a named field.
    pub(crate) fn bool(&mut self, field: &str) -> Result<bool, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);

        self.cursor += 1;

        arg_bool(self.values, index, self.input, self.offset, &label)
    }

    /// Reads one byte-sized channel argument for a named field.
    pub(crate) fn byte(&mut self, field: &str) -> Result<u8, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);

        self.cursor += 1;

        arg_byte(self.values, index, self.input, self.offset, &label)
    }

    /// Reads one raw typed argument without conversion.
    pub(crate) fn raw(&mut self, field: &str) -> Result<DataValue, crate::GameplayError> {
        let index = self.cursor;
        let label = self.label(field);

        self.cursor += 1;

        self.values.get(index).cloned().ok_or_else(|| {
            crate::GameplayError::at(
                crate::GameplayErrorKind::MalformedCallback,
                self.input,
                self.offset,
                format!("{label} missing argument {index}"),
            )
        })
    }

    /// Reads a task type argument as a numeric code or named symbol.
    pub(crate) fn task_type(&mut self, field: &str) -> Result<TaskTypeRef, crate::GameplayError> {
        let raw = self.raw(field)?;

        match &raw {
            DataValue::Int { value } => Ok(TaskTypeRef::Code { value: *value }),
            DataValue::Symbol { name } => Ok(TaskTypeRef::Named { name: name.clone() }),
            DataValue::Text { value } => Ok(TaskTypeRef::Named {
                name: value.clone(),
            }),
            other => Err(crate::error::GameplayError::invalid_value(
                self.input,
                self.offset,
                &self.label(field),
                "task type symbol or integer",
                other,
            )),
        }
    }

    /// Builds one invalid-choice error for an integer enum field.
    pub(crate) fn invalid_choice(
        &self,
        field: &str,
        expected: &str,
        actual: i32,
    ) -> crate::GameplayError {
        crate::GameplayError::at(
            crate::error::GameplayErrorKind::InvalidValue,
            self.input,
            self.offset,
            format!("{}: expected {expected}, found {actual}", self.label(field)),
        )
    }

    /// Returns all remaining unconsumed argument values.
    pub(crate) fn remaining(&self) -> &'a [DataValue] {
        self.values.get(self.cursor..).unwrap_or(&[])
    }

    /// Builds a context-qualified field label.
    fn label(&self, field: &str) -> String {
        format!("{}.{field}", self.context)
    }
}
