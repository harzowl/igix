//! Shared definition types and name-or-number script references.

/// Script task type reference preserving symbol names or numeric codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskTypeRef {
    /// Identifier, string or enum-constant symbol name.
    Named {
        /// Referenced symbol or task type name.
        name: String,
    },

    /// Resolved numeric task type code.
    Code {
        /// Numeric task type id.
        value: i32,
    },
}

impl TaskTypeRef {
    /// Returns the referenced symbol name when one is present.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Named { name } => Some(name),
            Self::Code { .. } => None,
        }
    }

    /// Returns the numeric code when one is present.
    #[must_use]
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::Named { .. } => None,
            Self::Code { value } => Some(*value),
        }
    }
}

/// Three byte-sized colour channels stored by ammunition definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorBytes {
    /// Red channel in the inclusive range 0..=255.
    pub red: u8,

    /// Green channel in the inclusive range 0..=255.
    pub green: u8,

    /// Blue channel in the inclusive range 0..=255.
    pub blue: u8,
}
