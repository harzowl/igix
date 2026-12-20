//! Unit tests for generic script runtime symbols and native bindings.

use igix_formats_qvm::QvmFile;

use crate::runtime::ScriptRuntime;
use crate::tests::{build_call_script, lazy_argument_code, parse_fixture};
use crate::{BootstrapErrorKind, Value, VmArguments};

/// Native `Outer` handler evaluating its second argument before its first.
fn outer_handler(
    runtime: &mut ScriptRuntime<Vec<String>>,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, crate::BootstrapError> {
    runtime.state_mut().push("Outer".to_owned());

    let second = arguments.evaluate(runtime, 1)?;

    runtime.state_mut().push(format!("arg1={second}"));

    let first = arguments.evaluate(runtime, 0)?;

    runtime.state_mut().push(format!("arg0={first}"));

    Ok(Value::Int { value: 1 })
}

/// Native `InnerA` handler recording its zero-argument call.
fn inner_a_handler(
    context: &mut ScriptRuntime<Vec<String>>,
    args: &mut VmArguments<'_>,
) -> Result<Value, crate::BootstrapError> {
    let _ = args.len();

    context.state_mut().push("InnerA".to_owned());

    Ok(Value::Int { value: 0 })
}

/// Native `InnerB` handler recording its zero-argument call.
fn inner_b_handler(
    runtime: &mut ScriptRuntime<Vec<String>>,
    _arguments: &mut VmArguments<'_>,
) -> Result<Value, crate::BootstrapError> {
    runtime.state_mut().extend(["InnerB".to_owned()]);

    Ok(Value::Unit)
}

/// Encodes the nested Outer/Inner runtime call fixture used by frame tests.
fn nested_call_fixture() -> Vec<u8> {
    let code = build_call_script(0, &[vec![0x0d, 1, 0x18, 0, 0, 0, 0, 0x12, 0x00]]);

    parse_fixture(&code, &["Outer", "Inner"], &[])
}

/// Native `Double` handler for integer argument doubling tests.
fn double_handler(
    runtime: &mut ScriptRuntime<()>,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, crate::BootstrapError> {
    let value = arguments.evaluate(runtime, 0)?;
    let value = runtime.resolve_value(value);

    match value {
        Value::Int { value } => Ok(Value::Int { value: value * 2 }),
        other => Ok(other),
    }
}

#[test]
fn script_runtime_dispatches_natives_with_lazy_argument_order() {
    let encoded = parse_fixture(&lazy_argument_code(), &["Outer", "InnerA", "InnerB"], &[]);
    let decoded = QvmFile::parse(&encoded).expect("valid runtime fixture");
    let mut runtime = ScriptRuntime::new(Vec::new());

    runtime
        .registry_mut()
        .register_function("Outer", outer_handler)
        .expect("register Outer");
    runtime
        .registry_mut()
        .register_function("InnerA", inner_a_handler)
        .expect("register InnerA");
    runtime
        .registry_mut()
        .register_function("InnerB", inner_b_handler)
        .expect("register InnerB");

    let summary = runtime.run("test/lazy-runtime.qvm", &decoded).expect("run");

    assert_eq!(summary.callbacks_recorded, 3);
    assert_eq!(
        runtime.state(),
        &vec![
            "Outer".to_owned(),
            "InnerB".to_owned(),
            "arg1=2".to_owned(),
            "InnerA".to_owned(),
            "arg0=1".to_owned(),
        ]
    );
}

#[test]
fn script_runtime_persists_globals_and_resolves_scoped_symbols() {
    let assign = parse_fixture(&[0x0d, 0, 0x03, 41, 0x2a, 0x00], &["x"], &[]);
    let assign_file = QvmFile::parse(&assign).expect("valid assign fixture");
    let read = parse_fixture(&[0x0d, 0, 0x10, 0x19, 0x00], &["x"], &[]);
    let read_file = QvmFile::parse(&read).expect("valid read fixture");
    let mut runtime = ScriptRuntime::new(());

    runtime.set_global_symbol("x", Value::Int { value: 7 });

    let scope = runtime.create_scope();

    assert!(
        runtime
            .symbols_mut()
            .set_scope(scope, "x", Value::Int { value: 10 })
    );
    runtime.push_scope(scope).expect("push scope");

    let scoped_result = runtime
        .run("test/scope.qvm", &assign_file)
        .expect("run scoped assign");

    assert_eq!(scoped_result.result, Value::Int { value: 41 });
    assert_eq!(runtime.symbol_value("x"), Some(Value::Int { value: 41 }));

    runtime.pop_scope().expect("pop scope");
    assert_eq!(runtime.symbol_value("x"), Some(Value::Int { value: 7 }));

    let global_result = runtime
        .run("test/read.qvm", &read_file)
        .expect("run global read")
        .result;

    assert_eq!(global_result, Value::Int { value: 8 });
}

#[test]
fn script_runtime_resolves_constants_and_pushes_native_returns() {
    let mut code = vec![0x0d, 0, 0x18];
    let arg_address = 12u32;

    code.extend_from_slice(&1u32.to_le_bytes());
    code.extend_from_slice(&arg_address.to_le_bytes());
    code.push(0x00);
    code.extend_from_slice(&[0x0d, 1, 0x00]);

    let bytes = parse_fixture(&code, &["Double", "VALUE"], &[]);
    let file = QvmFile::parse(&bytes).expect("valid call fixture");
    let mut runtime = ScriptRuntime::new(());

    runtime
        .registry_mut()
        .register_constant("VALUE", Value::Int { value: 5 })
        .expect("register VALUE");
    runtime
        .registry_mut()
        .register_function("Double", double_handler)
        .expect("register Double");

    let result = runtime
        .run("test/native-return.qvm", &file)
        .expect("run call")
        .result;

    assert_eq!(result, Value::Int { value: 10 });

    let truth = parse_fixture(&[0x0d, 0, 0x2b, 0x00], &["TRUE"], &[]);
    let truth_file = QvmFile::parse(&truth).expect("valid truth fixture");
    let truth_result = runtime
        .run("test/truth.qvm", &truth_file)
        .expect("run truth")
        .result;

    assert_eq!(truth_result, Value::Int { value: 1 });
}

#[test]
fn script_runtime_fails_closed_for_missing_duplicate_and_read_only_bindings() {
    let unknown = parse_fixture(&build_call_script(0, &[]), &["Mystery"], &[]);
    let unknown_file = QvmFile::parse(&unknown).expect("valid unknown fixture");
    let mut runtime = ScriptRuntime::new(());

    let error = runtime
        .run("test/unknown.qvm", &unknown_file)
        .expect_err("unknown callback fails");

    assert_eq!(error.kind(), BootstrapErrorKind::UnknownCallback);
    assert!(error.reason().contains("Mystery"));

    runtime
        .registry_mut()
        .register_function("Double", double_handler)
        .expect("register Double");

    let duplicate = runtime
        .registry_mut()
        .register_function("Double", double_handler)
        .expect_err("duplicate rejected");

    assert_eq!(duplicate.kind(), BootstrapErrorKind::DuplicateNativeBinding);

    let assign_true = parse_fixture(&[0x0d, 0, 0x0f, 0x2a, 0x00], &["TRUE"], &[]);
    let assign_file = QvmFile::parse(&assign_true).expect("valid constant fixture");
    let error = runtime
        .run("test/assign-constant.qvm", &assign_file)
        .expect_err("constant assignment rejected");

    assert_eq!(error.kind(), BootstrapErrorKind::ImmutableSymbol);
}

#[test]
fn script_runtime_shares_global_symbols_between_cooperating_runtimes() {
    let mut flow = ScriptRuntime::new(());

    flow.set_global_symbol("CutScene_1203.nTick", Value::Int { value: 12 });

    let mut ai = ScriptRuntime::new(()).with_shared_globals(flow.globals_handle());

    assert_eq!(
        ai.symbol_value("CutScene_1203.nTick"),
        Some(Value::Int { value: 12 })
    );

    ai.set_global_symbol("CutScene_1203.isFinished", Value::Bool { value: true });
    assert_eq!(
        flow.symbol_value("CutScene_1203.isFinished"),
        Some(Value::Bool { value: true })
    );

    let scope = ai.create_scope();

    assert!(
        ai.symbols_mut()
            .set_scope(scope, "nTick", Value::Int { value: 3 })
    );
    ai.push_scope(scope).expect("push task scope");
    ai.set_symbol("nTick", Value::Int { value: 4 });

    assert_eq!(ai.symbol_value("nTick"), Some(Value::Int { value: 4 }));
    assert_eq!(flow.symbol_value("nTick"), None);
}

#[test]
fn script_runtime_exposes_nested_call_frame_ids() {
    let encoded = nested_call_fixture();
    let mut runtime = ScriptRuntime::new(Vec::<String>::new());

    runtime
        .registry_mut()
        .register_function("Outer", |runtime, arguments| {
            let outer = runtime.current_call_id().expect("outer frame");

            assert_eq!(runtime.parent_call_id(), None);
            runtime.state_mut().push(format!("outer={outer}"));

            let _ = arguments.evaluate(runtime, 0)?;

            Ok(Value::Unit)
        })
        .expect("register Outer");
    runtime
        .registry_mut()
        .register_function("Inner", |runtime, _arguments| {
            assert!(runtime.current_call_id().is_some());
            assert!(runtime.parent_call_id().is_some());
            runtime.state_mut().push("inner".to_owned());

            Ok(Value::Unit)
        })
        .expect("register Inner");

    let file = QvmFile::parse(&encoded).expect("valid nested fixture");

    runtime.run("test/frames.qvm", &file).expect("run nested");

    assert_eq!(runtime.state().len(), 2);
    assert!(runtime.state()[0].starts_with("outer="));
    assert_eq!(runtime.state()[1], "inner");
}

#[test]
fn script_runtime_seeds_standard_game_constants() {
    let runtime = ScriptRuntime::new(());

    assert_eq!(
        runtime.symbol_value("GAME_FREQUENCY"),
        Some(Value::Int { value: 30 })
    );
    assert_eq!(
        runtime.symbol_value("WORLD_METER"),
        Some(Value::Int { value: 4096 })
    );
    assert_eq!(runtime.symbol_value("TRUE"), Some(Value::Int { value: 1 }));
    assert_eq!(runtime.symbol_value("FALSE"), Some(Value::Int { value: 0 }));

    let Some(Value::Float { value: pi }) = runtime.symbol_value("MATH_PI") else {
        panic!("MATH_PI must be a float constant");
    };

    assert!((pi - std::f32::consts::PI).abs() < 1.0e-6);
}

#[test]
fn script_runtime_validates_every_call_site_statically() {
    let encoded = nested_call_fixture();
    let decoded = QvmFile::parse(&encoded).expect("valid fixture");
    let mut runtime = ScriptRuntime::new(());

    runtime
        .registry_mut()
        .register_function("Outer", |_runtime, _arguments| Ok(Value::Int { value: 0 }))
        .expect("register Outer");

    let error = runtime
        .validate_calls("test/static-calls.qvm", &decoded)
        .expect_err("nested unbound callback");
    assert_eq!(error.kind(), BootstrapErrorKind::UnknownCallback);

    runtime
        .registry_mut()
        .register_function("Inner", |_runtime, _arguments| Ok(Value::Unit))
        .expect("register Inner");
    runtime
        .validate_calls("test/static-calls.qvm", &decoded)
        .expect("all call sites bound");
}

#[test]
fn script_runtime_updates_existing_and_new_keys_through_borrowed_names() {
    let mut runtime = ScriptRuntime::new(());

    runtime.set_global_symbol("Task.field", Value::Int { value: 1 });
    runtime.set_global_symbol_ref("Task.field", Value::Int { value: 2 });
    runtime.set_global_symbol_ref("Task.other", Value::Bool { value: true });

    assert_eq!(
        runtime.symbol_value("Task.field"),
        Some(Value::Int { value: 2 })
    );
    assert_eq!(
        runtime.symbol_value("Task.other"),
        Some(Value::Bool { value: true })
    );

    let scope = runtime.create_scope();

    assert!(runtime.set_scope_symbol_ref(scope, "nTick", Value::Int { value: 3 }));
    assert!(runtime.set_scope_symbol_ref(scope, "nTick", Value::Int { value: 4 }));
    runtime.push_scope(scope).expect("push task scope");

    assert_eq!(runtime.symbol_value("nTick"), Some(Value::Int { value: 4 }));
}

#[test]
fn script_runtime_writes_update_existing_global_without_reallocating_semantics() {
    let mut runtime = ScriptRuntime::new(());

    runtime.set_global_symbol("Counter", Value::Int { value: 1 });

    let scope = runtime.create_scope();

    assert!(
        runtime
            .symbols_mut()
            .set_scope(scope, "local", Value::Int { value: 2 })
    );
    runtime.push_scope(scope).expect("push scope");

    assert_eq!(
        runtime
            .symbols_mut()
            .write("local", Value::Int { value: 5 }),
        Value::Int { value: 5 }
    );
    assert_eq!(
        runtime
            .symbols_mut()
            .write("Counter", Value::Int { value: 6 }),
        Value::Int { value: 6 }
    );

    assert_eq!(runtime.symbol_value("local"), Some(Value::Int { value: 5 }));
    assert_eq!(
        runtime.symbol_value("Counter"),
        Some(Value::Int { value: 6 })
    );
}
