//! Typed bootstrap runtime values and kind labels.

use std::fmt;

/// One runtime value on the bootstrap QVM stack.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Signed 32-bit integer value.
    Int {
        /// Stored integer payload.
        value: i32,
    },

    /// IEEE-754 float32 value.
    Float {
        /// Stored float payload.
        value: f32,
    },

    /// Logical boolean value supplied by typed runtime hosts.
    Bool {
        /// Stored truth value.
        value: bool,
    },

    /// String-table or inline string literal value.
    String {
        /// Decoded Latin-1 text payload.
        text: String,
    },

    /// Identifier or function symbol name distinct from a string literal.
    Identifier {
        /// Symbol name text.
        name: String,
    },

    /// Unit result returned by a recording callback.
    Unit,
}

impl Value {
    /// Creates a signed 32-bit integer runtime value.
    #[must_use]
    pub const fn int(value: i32) -> Self {
        Self::Int { value }
    }

    /// Converts a boolean condition into an integer zero-or-one runtime value.
    #[must_use]
    pub(crate) fn from_flag(value: bool) -> Self {
        Self::Int {
            value: i32::from(value),
        }
    }

    /// Returns the runtime kind label used in diagnostics.
    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Int { .. } => "int",
            Self::Float { .. } => "float",
            Self::Bool { .. } => "bool",
            Self::String { .. } => "string",
            Self::Identifier { .. } => "identifier",
            Self::Unit => "unit",
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int { value } => write!(formatter, "{value}"),
            Self::Float { value } => write!(formatter, "{value}"),
            Self::Bool { value } => write!(formatter, "{value}"),
            Self::String { text } => write!(formatter, "{text:?}"),
            Self::Identifier { name } => write!(formatter, "{name}"),
            Self::Unit => formatter.write_str("unit"),
        }
    }
}
