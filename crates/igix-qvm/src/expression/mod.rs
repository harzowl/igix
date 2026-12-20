//! Task-field expression parsing and evaluation.

mod eval;
mod lexer;
mod parser;
mod types;

pub use types::{BinaryOp, Expr, ExpressionEnvironment, ExpressionError, Scalar, UnaryOp};

impl Expr {
    /// Parses one task-expression source string.
    pub fn parse(source: &str) -> Result<Self, ExpressionError> {
        parser::parse(source)
    }

    /// Evaluates this expression with the supplied environment.
    pub fn evaluate(
        &self,
        environment: &mut dyn ExpressionEnvironment,
    ) -> Result<Scalar, ExpressionError> {
        eval::evaluate(self, environment)
    }
}

#[cfg(test)]
mod tests;
