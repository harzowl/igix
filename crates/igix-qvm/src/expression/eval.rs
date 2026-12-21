//! Task-expression AST evaluation.

use std::cmp::Ordering;

use super::types::{BinaryOp, Expr, ExpressionEnvironment, ExpressionError, Scalar, UnaryOp};

impl Expr {
    /// Evaluates one expression AST with an environment.
    pub fn evaluate(
        &self,
        environment: &mut dyn ExpressionEnvironment,
    ) -> Result<Scalar, ExpressionError> {
        evaluate_expression(self, environment)
    }
}

/// Evaluates one expression node recursively.
fn evaluate_expression(
    expression: &Expr,
    environment: &mut dyn ExpressionEnvironment,
) -> Result<Scalar, ExpressionError> {
    match expression {
        Expr::Int { value } => Ok(Scalar::Int { value: *value }),
        Expr::Float { value } => Ok(Scalar::Float { value: *value }),
        Expr::Bool { value } => Ok(Scalar::Bool { value: *value }),
        Expr::Text { value } => Ok(Scalar::Text {
            value: value.clone(),
        }),
        Expr::Reference { name } => resolve_reference(environment, name),
        Expr::Call { name, arguments } => evaluate_call(environment, name, arguments),
        Expr::Unary { operator, operand } => {
            let value = evaluate_expression(operand, environment)?;

            evaluate_unary(*operator, value)
        }
        Expr::Binary {
            operator,
            left,
            right,
        } => evaluate_binary_node(environment, *operator, left, right),
        Expr::Conditional {
            condition,
            when_true,
            when_false,
        } => evaluate_conditional(environment, condition, when_true, when_false),
        Expr::Assign { name, value } => {
            let value = evaluate_expression(value, environment)?;

            environment.assign(name, value.clone())?;

            Ok(value)
        }
    }
}

/// Evaluates one conditional node and its lazily selected branch.
fn evaluate_conditional(
    environment: &mut dyn ExpressionEnvironment,
    condition: &Expr,
    when_true: &Expr,
    when_false: &Expr,
) -> Result<Scalar, ExpressionError> {
    let selected = if evaluate_expression(condition, environment)?.truthy() {
        when_true
    } else {
        when_false
    };

    evaluate_expression(selected, environment)
}

/// Resolves one expression reference and fails when the name is unknown.
fn resolve_reference(
    environment: &mut dyn ExpressionEnvironment,
    name: &str,
) -> Result<Scalar, ExpressionError> {
    environment
        .resolve(name)?
        .ok_or_else(|| ExpressionError::new(format!("unknown reference '{name}'")))
}

/// Evaluates a function call expression.
fn evaluate_call(
    environment: &mut dyn ExpressionEnvironment,
    name: &str,
    arguments: &[Expr],
) -> Result<Scalar, ExpressionError> {
    let mut values = Vec::with_capacity(arguments.len());

    for argument in arguments {
        values.push(evaluate_expression(argument, environment)?);
    }

    environment
        .call(name, &values)?
        .ok_or_else(|| ExpressionError::new(format!("unknown function '{name}'")))
}

/// Handles short-circuit logical operators and ordinary binary evaluation.
fn evaluate_binary_node(
    environment: &mut dyn ExpressionEnvironment,
    operator: BinaryOp,
    left: &Expr,
    right: &Expr,
) -> Result<Scalar, ExpressionError> {
    let left_value = evaluate_expression(left, environment)?;

    if operator == BinaryOp::And && !left_value.truthy() {
        return Ok(Scalar::Bool { value: false });
    }

    if operator == BinaryOp::Or && left_value.truthy() {
        return Ok(Scalar::Bool { value: true });
    }

    let right_value = evaluate_expression(right, environment)?;

    evaluate_binary(operator, left_value, right_value)
}

/// Evaluates unary logical or numeric operators.
fn evaluate_unary(operator: UnaryOp, value: Scalar) -> Result<Scalar, ExpressionError> {
    match operator {
        UnaryOp::Not => Ok(Scalar::Bool {
            value: !value.truthy(),
        }),
        UnaryOp::Negate => negate_scalar(value),
        UnaryOp::Plus => value
            .as_float()
            .map(|value| Scalar::Float { value })
            .ok_or_else(|| ExpressionError::new(format!("cannot apply unary plus to {value}"))),
        UnaryOp::BitwiseNot => value
            .as_int()
            .map(|value| Scalar::Int { value: !value })
            .ok_or_else(|| ExpressionError::new(format!("cannot invert {value}"))),
    }
}

/// Negates an integer or float scalar.
fn negate_scalar(value: Scalar) -> Result<Scalar, ExpressionError> {
    match value {
        Scalar::Int { value } => Ok(Scalar::Int {
            value: value.wrapping_neg(),
        }),
        Scalar::Float { value } => Ok(Scalar::Float { value: -value }),
        other => Err(ExpressionError::new(format!("cannot negate {other}"))),
    }
}

/// Evaluates a binary operator on two scalar values.
fn evaluate_binary(
    operator: BinaryOp,
    left: Scalar,
    right: Scalar,
) -> Result<Scalar, ExpressionError> {
    match operator {
        BinaryOp::Or => logical_result(left.truthy() || right.truthy()),
        BinaryOp::And => logical_result(left.truthy() && right.truthy()),
        BinaryOp::Eq => Ok(Scalar::Bool {
            value: scalar_eq(&left, &right),
        }),
        BinaryOp::Ne => Ok(Scalar::Bool {
            value: !scalar_eq(&left, &right),
        }),
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            compare_binary(operator, &left, &right)
        }
        BinaryOp::Add => add_binary(left, right),
        BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => arithmetic_binary(operator, left, right),
        BinaryOp::BitwiseOr
        | BinaryOp::BitwiseXor
        | BinaryOp::BitwiseAnd
        | BinaryOp::Shl
        | BinaryOp::Shr => int_arithmetic(operator, &left, &right),
        BinaryOp::Comma => Ok(right),
    }
}

/// Wraps a boolean logical result.
fn logical_result(value: bool) -> Result<Scalar, ExpressionError> {
    Ok(Scalar::Bool { value })
}

/// Reports scalar equality across text, bool and numeric values.
fn scalar_eq(left: &Scalar, right: &Scalar) -> bool {
    match (left, right) {
        (Scalar::Text { value: left }, Scalar::Text { value: right }) => left == right,
        (Scalar::Bool { value: left }, Scalar::Bool { value: right }) => left == right,
        (Scalar::Text { .. }, _) | (_, Scalar::Text { .. }) => false,
        (left, right) => match (left.as_float(), right.as_float()) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        },
    }
}

/// Evaluates one ordering comparison.
fn compare_binary(
    operator: BinaryOp,
    left: &Scalar,
    right: &Scalar,
) -> Result<Scalar, ExpressionError> {
    let ordering = compare_ordering(left, right)
        .ok_or_else(|| ExpressionError::new(format!("cannot compare {left} and {right}")))?;

    Ok(Scalar::Bool {
        value: ordering_matches(operator, ordering),
    })
}

/// Computes a comparison ordering across text and numeric operands.
fn compare_ordering(left: &Scalar, right: &Scalar) -> Option<Ordering> {
    match (left, right) {
        (Scalar::Text { value: left }, Scalar::Text { value: right }) => Some(left.cmp(right)),
        (Scalar::Text { .. }, _) | (_, Scalar::Text { .. }) => None,
        (left, right) => left.as_float()?.partial_cmp(&right.as_float()?),
    }
}

/// Maps a comparison operator onto one ordering result.
fn ordering_matches(operator: BinaryOp, ordering: Ordering) -> bool {
    match operator {
        BinaryOp::Lt => ordering.is_lt(),
        BinaryOp::Le => ordering.is_le(),
        BinaryOp::Gt => ordering.is_gt(),
        BinaryOp::Ge => ordering.is_ge(),
        _ => false,
    }
}

/// Adds numeric or text operands.
fn add_binary(left: Scalar, right: Scalar) -> Result<Scalar, ExpressionError> {
    if let (Scalar::Text { value: left }, Scalar::Text { value: right }) = (&left, &right) {
        return Ok(Scalar::Text {
            value: format!("{left}{right}"),
        });
    }

    arithmetic_binary(BinaryOp::Add, left, right)
}

/// Executes numeric arithmetic with float promotion.
fn arithmetic_binary(
    operator: BinaryOp,
    left: Scalar,
    right: Scalar,
) -> Result<Scalar, ExpressionError> {
    if matches!(left, Scalar::Float { .. }) || matches!(right, Scalar::Float { .. }) {
        return float_arithmetic(operator, &left, &right);
    }

    int_arithmetic(operator, &left, &right)
}

/// Executes float arithmetic, rejecting zero division.
fn float_arithmetic(
    operator: BinaryOp,
    left: &Scalar,
    right: &Scalar,
) -> Result<Scalar, ExpressionError> {
    let left = left
        .as_float()
        .ok_or_else(|| ExpressionError::new("arithmetic requires numeric operands"))?;
    let right = right
        .as_float()
        .ok_or_else(|| ExpressionError::new("arithmetic requires numeric operands"))?;

    if operator == BinaryOp::Div && right == 0.0 {
        return Err(ExpressionError::new("division by zero"));
    }

    let value = match operator {
        BinaryOp::Add => left + right,
        BinaryOp::Sub => left - right,
        BinaryOp::Mul => left * right,
        BinaryOp::Div => left / right,
        _ => return Err(ExpressionError::new("unsupported float operator")),
    };

    Ok(Scalar::Float { value })
}

/// Executes integer arithmetic, rejecting zero division.
fn int_arithmetic(
    operator: BinaryOp,
    left: &Scalar,
    right: &Scalar,
) -> Result<Scalar, ExpressionError> {
    let left = left
        .as_int()
        .ok_or_else(|| ExpressionError::new("arithmetic requires numeric operands"))?;
    let right = right
        .as_int()
        .ok_or_else(|| ExpressionError::new("arithmetic requires numeric operands"))?;

    if operator == BinaryOp::Div && right == 0 {
        return Err(ExpressionError::new("division by zero"));
    }

    let value = match operator {
        BinaryOp::Add => left.wrapping_add(right),
        BinaryOp::Sub => left.wrapping_sub(right),
        BinaryOp::Mul => left.wrapping_mul(right),
        BinaryOp::Div => left.wrapping_div(right),
        BinaryOp::BitwiseOr => left | right,
        BinaryOp::BitwiseXor => left ^ right,
        BinaryOp::BitwiseAnd => left & right,
        BinaryOp::Shl => left.wrapping_shl((right & 0x1f) as u32),
        BinaryOp::Shr => left >> (right & 0x1f) as u32,
        _ => return Err(ExpressionError::new("unsupported integer operator")),
    };

    Ok(Scalar::Int { value })
}
