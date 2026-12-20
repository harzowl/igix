//! Expression value, AST and environment types.

use std::fmt;

/// Scalar value used by task expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    /// Signed integer value.
    Int {
        /// Stored integer payload.
        value: i64,
    },

    /// Floating-point value.
    Float {
        /// Stored float payload.
        value: f64,
    },

    /// Boolean value.
    Bool {
        /// Stored truth value.
        value: bool,
    },

    /// Quoted text or identifier text value.
    Text {
        /// Stored text payload.
        value: String,
    },
}

impl Scalar {
    /// Converts a scalar into a truth value for logical operators and conditions.
    #[must_use]
    pub fn truthy(&self) -> bool {
        match self {
            Self::Int { value } => *value != 0,
            Self::Float { value } => *value != 0.0,
            Self::Bool { value } => *value,
            Self::Text { value } => !value.is_empty(),
        }
    }

    /// Converts a scalar into a float for arithmetic or `None` for text.
    #[must_use]
    pub fn as_float(&self) -> Option<f64> {
        match self {
            Self::Int { value } => Some(*value as f64),
            Self::Float { value } => Some(*value),
            Self::Bool { value } => Some(f64::from(u8::from(*value))),
            Self::Text { .. } => None,
        }
    }

    /// Converts a scalar into an integer using truncation toward zero.
    #[must_use]
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int { value } => Some(*value),
            Self::Float { value } => Some(value.trunc() as i64),
            Self::Bool { value } => Some(i64::from(*value)),
            Self::Text { .. } => None,
        }
    }
}

impl fmt::Display for Scalar {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rendered = match self {
            Self::Int { value } => value.to_string(),
            Self::Float { value } => value.to_string(),
            Self::Bool { value } => value.to_string(),
            Self::Text { value } => return formatter.write_str(value),
        };

        formatter.write_str(&rendered)
    }
}

/// Unary expression operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Logical negation.
    Not,

    /// Numeric negation.
    Negate,

    /// Numeric identity.
    Plus,

    /// Bitwise one's complement.
    BitwiseNot,
}

/// Binary expression operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// Logical or.
    Or,

    /// Logical and.
    And,

    /// Equality comparison.
    Eq,

    /// Inequality comparison.
    Ne,

    /// Less-than comparison.
    Lt,

    /// Less-than-or-equal comparison.
    Le,

    /// Greater-than comparison.
    Gt,

    /// Greater-than-or-equal comparison.
    Ge,

    /// Numeric or string addition.
    Add,

    /// Numeric subtraction.
    Sub,

    /// Numeric multiplication.
    Mul,

    /// Numeric division.
    Div,

    /// Combines integer operands with bitwise OR.
    BitwiseOr,

    /// Combines integer operands with bitwise XOR.
    BitwiseXor,

    /// Combines integer operands with bitwise AND.
    BitwiseAnd,

    /// Shifts an integer left by a masked count.
    Shl,

    /// Shifts a signed integer right by a masked count.
    Shr,

    /// Sequential comma expression returning its right operand.
    Comma,
}

/// Parsed task-expression node.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Integer literal.
    Int {
        /// Constant integer payload.
        value: i64,
    },

    /// Floating-point literal.
    Float {
        /// Constant float payload.
        value: f64,
    },

    /// Boolean literal.
    Bool {
        /// Constant truth value.
        value: bool,
    },

    /// String literal.
    Text {
        /// Constant text payload.
        value: String,
    },

    /// Task field, `this.field` or constant reference.
    Reference {
        /// Dotted reference name.
        name: String,
    },

    /// Function call expression.
    Call {
        /// Called function name.
        name: String,

        /// Evaluated argument expressions in source order.
        arguments: Vec<Expr>,
    },

    /// Unary expression.
    Unary {
        /// Applied unary operator.
        operator: UnaryOp,

        /// Operand expression.
        operand: Box<Expr>,
    },

    /// Binary expression.
    Binary {
        /// Applied binary operator.
        operator: BinaryOp,

        /// Left operand.
        left: Box<Expr>,

        /// Right operand.
        right: Box<Expr>,
    },

    /// Conditional ternary expression.
    Conditional {
        /// Test expression.
        condition: Box<Expr>,

        /// Value selected when the condition is true.
        when_true: Box<Expr>,

        /// Value selected when the condition is false.
        when_false: Box<Expr>,
    },

    /// Assignment to one named symbol.
    Assign {
        /// Destination reference name.
        name: String,

        /// Assigned value expression.
        value: Box<Expr>,
    },
}

/// Expression parse or evaluation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionError {
    /// Failure category description.
    message: String,

    /// Character or token offset where parsing failed.
    offset: Option<usize>,
}

impl ExpressionError {
    /// Creates an expression error without a source offset.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            offset: None,
        }
    }

    /// Creates a parse error at a source offset.
    pub(crate) fn at(message: impl Into<String>, offset: usize) -> Self {
        Self {
            message: message.into(),
            offset: Some(offset),
        }
    }

    /// Returns the diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the source offset when one is known.
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }
}

impl fmt::Display for ExpressionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.offset {
            Some(offset) => write!(formatter, "{} at offset {offset}", self.message),
            None => formatter.write_str(&self.message),
        }
    }
}

impl std::error::Error for ExpressionError {}

/// Symbol and function environment used when evaluating task expressions.
pub trait ExpressionEnvironment {
    /// Resolves one reference name such as `Task_42.isOpen` or `this.nTick`.
    fn resolve(&mut self, name: &str) -> Result<Option<Scalar>, ExpressionError>;

    /// Invokes one expression function when supported.
    fn call(&mut self, name: &str, _args: &[Scalar]) -> Result<Option<Scalar>, ExpressionError> {
        Err(ExpressionError::new(format!(
            "unsupported expression function '{name}'"
        )))
    }

    /// Assigns one reference name when the environment is writable.
    fn assign(&mut self, name: &str, _value: Scalar) -> Result<(), ExpressionError> {
        Err(ExpressionError::new(format!(
            "cannot assign to '{name}' in this environment"
        )))
    }
}
