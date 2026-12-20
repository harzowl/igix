//! Dynamic expression evaluation backed by one script runtime.

use crate::expression::{Expr, ExpressionEnvironment, ExpressionError, Scalar};
use crate::host::VmHost;
use crate::runtime::ScriptRuntime;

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
        let value = self
            .runtime
            .symbol_value(name)
            .and_then(Scalar::from_runtime_value)
            .unwrap_or(Scalar::Int { value: 0 });

        Ok(Some(value))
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
            .write_symbol(name, value.to_runtime_value())
            .map_err(|error| ExpressionError::new(error.to_string()))?;

        Ok(())
    }
}
