//! Unit tests for expression operators and runtime-backed evaluation.

use crate::expression::{Expr, Scalar};
use crate::runtime::ScriptRuntime;
use crate::value::Value;

/// Native expression function returning twice its first integer argument.
fn twice_handler(
    _runtime: &mut ScriptRuntime<()>,
    args: &[Scalar],
) -> Result<Scalar, crate::BootstrapError> {
    let value = args.first().and_then(Scalar::as_int).unwrap_or(0);

    Ok(Scalar::Int { value: value * 2 })
}

#[test]
fn expression_supports_retail_bitwise_conditional_comma_and_assignment() {
    let mut runtime = ScriptRuntime::new(());

    runtime.set_global_symbol("n", Value::Int { value: 5 });

    let selected = runtime
        .evaluate_expression("n > 3 && TRUE ? n * 2 : 0")
        .expect("conditional expression");

    assert_eq!(selected, Scalar::Int { value: 10 });

    let bitwise = runtime
        .evaluate_expression("~0 & 15 | 1 << 4 ^ 1")
        .expect("bitwise expression");

    assert_eq!(bitwise, Scalar::Int { value: 31 });

    let assigned = runtime
        .evaluate_expression("x = 4, x + 1")
        .expect("assignment expression");

    assert_eq!(assigned, Scalar::Int { value: 5 });
    assert_eq!(runtime.symbol_value("x"), Some(Value::Int { value: 4 }));
}

#[test]
fn expression_calls_registered_native_and_uses_runtime_symbols() {
    let mut runtime = ScriptRuntime::new(());

    runtime
        .registry_mut()
        .register_expression_function("Twice", twice_handler)
        .expect("register expression function");
    runtime.set_global_symbol("count", Value::Int { value: 6 });

    let result = runtime
        .evaluate_expression("Twice(count) == 12 && !FALSE")
        .expect("native expression call");

    assert_eq!(result, Scalar::Bool { value: true });

    let unknown = Expr::parse("Missing(1)").expect("parse unknown call");
    let error = runtime
        .evaluate_parsed_expression(&unknown)
        .expect_err("unknown function fails");

    assert!(error.message().contains("Missing"));
}

#[test]
fn expression_tolerates_trailing_unrecognized_character() {
    let mut runtime = ScriptRuntime::new(());

    runtime.set_global_symbol("Terminal_552.isHacked", Value::Int { value: 1 });

    let value = runtime
        .evaluate_expression("Terminal_552.isHacked`")
        .expect("trailing backtick ends token stream");

    assert_eq!(value, Scalar::Int { value: 1 });
}
