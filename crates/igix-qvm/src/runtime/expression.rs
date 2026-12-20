//! Dynamic expression evaluation backed by one script runtime.

use crate::expression::{Expr, ExpressionEnvironment, ExpressionError, Scalar};
use crate::host::VmHost;
use crate::runtime::ScriptRuntime;
use crate::value::Value;

impl<S> ScriptRuntime<S> {
    /// Parses and evaluates one task-expression source string.
    pub fn evaluate_expression(&mut self, source: &str) -> Result<Scalar, ExpressionError> {
        let expression = Expr::parse(source)?;

        self.evaluate_parsed_expression(&expression)
    }

    /// Evaluates one already parsed expression against runtime symbols and bindings.
    pub fn evaluate_parsed_expression(
        &mut self,
        expression: &Expr,
    ) -> Result<Scalar, ExpressionError> {
        let mut environment = RuntimeExpressionEnvironment { runtime: self };

        expression.evaluate(&mut environment)
    }
}

/// Expression environment backed by one generic script runtime.
struct RuntimeExpressionEnvironment<'a, S> {
    /// Runtime providing symbols, constants and expression functions.
    runtime: &'a mut ScriptRuntime<S>,
}

impl<S> ExpressionEnvironment for RuntimeExpressionEnvironment<'_, S> {
    fn resolve(&mut self, name: &str) -> Result<Option<Scalar>, ExpressionError> {
        Ok(self.runtime.symbol_value(name).and_then(value_to_scalar))
    }

    fn call(&mut self, name: &str, args: &[Scalar]) -> Result<Option<Scalar>, ExpressionError> {
        let Some(function) = self.runtime.registry().expression_function(name) else {
            return Ok(None);
        };

        function(self.runtime, args)
            .map(Some)
            .map_err(|error| ExpressionError::new(error.to_string()))
    }

    fn assign(&mut self, name: &str, value: Scalar) -> Result<(), ExpressionError> {
        self.runtime
            .write_symbol(name, scalar_to_value(value))
            .map_err(|error| ExpressionError::new(error.to_string()))?;

        Ok(())
    }
}

/// Converts one runtime value into an expression scalar when representable.
fn value_to_scalar(value: Value) -> Option<Scalar> {
    match value {
        Value::Int { value } => Some(Scalar::Int {
            value: i64::from(value),
        }),
        Value::Float { value } => Some(Scalar::Float {
            value: f64::from(value),
        }),
        Value::String { text } => Some(Scalar::Text { value: text }),
        Value::Identifier { name } => Some(Scalar::Text { value: name }),
        Value::Unit => None,
    }
}

/// Converts one expression scalar into a runtime value.
fn scalar_to_value(value: Scalar) -> Value {
    match value {
        Scalar::Int { value } => Value::Int {
            value: value as i32,
        },
        Scalar::Float { value } => Value::Float {
            value: value as f32,
        },
        Scalar::Bool { value } => Value::Int {
            value: i32::from(value),
        },
        Scalar::Text { value } => Value::String { text: value },
    }
}
