//! Task-field expression parsing and evaluation.

mod eval;
mod lexer;
mod parser;
mod types;

pub use types::{BinaryOp, Expr, ExpressionEnvironment, ExpressionError, Scalar, UnaryOp};

#[cfg(test)]
mod tests;
