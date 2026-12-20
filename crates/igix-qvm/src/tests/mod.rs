//! Unit tests for the QVM bytecode VM, symbols, laziness and recording runtime.

use igix_formats_qvm::QvmFile;
use igix_test_support::build_qvm_file;

use crate::{
    BootstrapError, BootstrapErrorKind, ExecutionLimits, ExecutionSummary, Interpreter,
    ScriptRuntime, Value,
};

pub(crate) fn build_call_script(identifier_index: u8, argument_blocks: &[Vec<u8>]) -> Vec<u8> {
    let mut code = vec![0x0d, identifier_index];
    let nargs = argument_blocks.len() as u32;
    let call_pc = code.len();

    code.push(0x18);
    code.extend_from_slice(&nargs.to_le_bytes());

    for _ in argument_blocks {
        code.extend_from_slice(&0_u32.to_le_bytes());
    }

    let branch_pc = code.len();

    code.extend_from_slice(&[0x14, 0, 0, 0, 0]);

    let mut block_offsets = Vec::new();

    for block in argument_blocks {
        block_offsets.push(code.len() as u32);
        code.extend_from_slice(block);
        code.push(0x00);
    }

    let branch_target = code.len() as u32;
    let relative = branch_target as i32 - (branch_pc + 5) as i32;

    code[branch_pc + 1..branch_pc + 5].copy_from_slice(&relative.to_le_bytes());

    for (index, offset) in block_offsets.iter().enumerate() {
        let slot = call_pc + 5 + index * 4;

        code[slot..slot + 4].copy_from_slice(&offset.to_le_bytes());
    }

    code.push(0x12);
    code.push(0x00);

    code
}

pub(crate) fn parse_fixture(code: &[u8], identifiers: &[&str], strings: &[&str]) -> Vec<u8> {
    build_qvm_file(code, identifiers, strings)
}

/// Builds a script runtime with bootstrap recording bindings registered.
fn recording_runtime() -> ScriptRuntime<()> {
    ScriptRuntime::with_recording_bindings(
        (),
        &[
            "DefineMission",
            "Task_DeclareParameters",
            "Task_New",
            "CreateTerrainTileMap",
            "CreateTerrainMaterial",
            "DefineMagicObj",
        ],
    )
    .expect("recording runtime")
}

fn execute(
    bytes: &[u8],
    script: &str,
    limits: ExecutionLimits,
) -> (Result<ExecutionSummary, BootstrapError>, ScriptRuntime<()>) {
    let file = QvmFile::parse(bytes).expect("valid QVM fixture");
    let mut host = recording_runtime();
    let result = Interpreter::with_limits(limits).run_with_host(script, &file, &mut host);

    (result, host)
}

fn expect_error(bytes: &[u8], limits: ExecutionLimits) -> BootstrapError {
    execute(bytes, "test/script.qvm", limits)
        .0
        .expect_err("bootstrap failure expected")
}

#[test]
fn call_records_typed_arguments_and_preserves_script_pc() {
    let blocks = vec![
        vec![0x03, 7],
        vec![0x05, 0, 0, 0x20, 0x40],
        vec![0x07, b'o', b'k', 0],
        vec![0x0b, b'T', b'R', b'U', b'E', 0],
    ];
    let code = build_call_script(0, &blocks);
    let bytes = parse_fixture(&code, &["DefineMission"], &[]);
    let (result, host) = execute(
        &bytes,
        "missions/location0/level1/mission.qvm",
        ExecutionLimits::default(),
    );
    let summary = result.expect("bootstrap succeeds");

    assert_eq!(summary.callbacks_recorded, 1);
    assert!(summary.instructions_executed > 0);
    assert_eq!(summary.result, Value::Int { value: 0 });
    assert_eq!(host.recorded_calls().len(), 1);

    let call = &host.recorded_calls()[0];

    assert_eq!(call.script, "missions/location0/level1/mission.qvm");
    assert_eq!(call.pc, 2);
    assert_eq!(call.name, "DefineMission");
    assert_eq!(call.arguments.len(), 4);
    assert_eq!(call.arguments[0], Value::Int { value: 7 });
    assert_eq!(call.arguments[1], Value::Float { value: 2.5 });
    assert_eq!(
        call.arguments[2],
        Value::String {
            text: "ok".to_owned()
        }
    );
    assert_eq!(
        call.arguments[3],
        Value::Identifier {
            name: "TRUE".to_owned()
        }
    );
}

#[test]
fn each_registered_recording_callback_records_its_script_name() {
    let names = [
        "DefineMission",
        "Task_DeclareParameters",
        "Task_New",
        "CreateTerrainTileMap",
        "CreateTerrainMaterial",
        "DefineMagicObj",
    ];

    for (index, expected_name) in names.iter().enumerate() {
        let code = build_call_script(index as u8, &[]);
        let bytes = parse_fixture(&code, &names, &[]);
        let (result, host) = execute(&bytes, "test/all.qvm", ExecutionLimits::default());

        result.expect("callback recorded");
        assert_eq!(host.recorded_calls()[0].name, *expected_name);
    }
}

#[test]
fn minus_branches_and_empty_break_return_numeric_values() {
    let negative_float = parse_fixture(&[0x05, 0, 0, 0x20, 0x40, 0x2c, 0x00], &[], &[]);
    let (result, _) = execute(
        &negative_float,
        "test/float.qvm",
        ExecutionLimits::default(),
    );

    assert_eq!(
        result.expect("float run").result,
        Value::Float { value: -2.5 }
    );

    let negative_int = parse_fixture(&[0x03, 5, 0x2c, 0x00], &[], &[]);
    let (result, _) = execute(&negative_int, "test/int.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("int run").result, Value::Int { value: -5 });

    let skip = parse_fixture(&[0x14, 5, 0, 0, 0, 0x15, 0, 0, 0, 0, 0x00], &[], &[]);
    let (result, _) = execute(&skip, "test/branch.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("branch run").result, Value::Int { value: 0 });
}

#[test]
fn stack_errors_fail_with_script_pc() {
    let underflow = parse_fixture(&[0x12], &[], &[]);

    assert_eq!(
        expect_error(&underflow, ExecutionLimits::default()).kind(),
        BootstrapErrorKind::StackUnderflow
    );

    let overflow = parse_fixture(&[0x0f, 0x0f, 0x00], &[], &[]);
    let error = expect_error(
        &overflow,
        ExecutionLimits {
            max_stack: 1,
            ..ExecutionLimits::default()
        },
    );

    assert_eq!(error.kind(), BootstrapErrorKind::StackOverflow);
    assert_eq!(error.pc(), Some(1));
}

#[test]
fn execution_budgets_fail_closed_with_explicit_kinds() {
    let loop_code = parse_fixture(&[0x14, 0xfb, 0xff, 0xff, 0xff], &[], &[]);
    let error = expect_error(
        &loop_code,
        ExecutionLimits {
            max_instructions: 10,
            ..ExecutionLimits::default()
        },
    );

    assert_eq!(error.kind(), BootstrapErrorKind::InstructionBudgetExceeded);

    let call_code = build_call_script(0, &[vec![0x0f]]);
    let bytes = parse_fixture(&call_code, &["DefineMission"], &[]);
    let error = expect_error(
        &bytes,
        ExecutionLimits {
            max_depth: 1,
            ..ExecutionLimits::default()
        },
    );

    assert_eq!(error.kind(), BootstrapErrorKind::DepthBudgetExceeded);

    let end_branch = parse_fixture(&[0x14, 0, 0, 0, 0], &[], &[]);

    assert_eq!(
        expect_error(&end_branch, ExecutionLimits::default()).kind(),
        BootstrapErrorKind::InvalidProgramCounter
    );
}

#[test]
fn unknown_callbacks_bad_targets_and_unit_misuse_fail_closed() {
    let unknown_code = build_call_script(0, &[]);
    let bytes = parse_fixture(&unknown_code, &["Mystery"], &[]);
    let error = expect_error(&bytes, ExecutionLimits::default());

    assert_eq!(error.kind(), BootstrapErrorKind::UnknownCallback);
    assert_eq!(error.pc(), Some(2));
    assert!(error.reason().contains("Mystery"));

    let bad_target = parse_fixture(&[0x0f, 0x18, 0, 0, 0, 0], &[], &[]);

    assert_eq!(
        expect_error(&bad_target, ExecutionLimits::default()).kind(),
        BootstrapErrorKind::CallTargetNotCallable
    );

    let unit_code = parse_fixture(
        &[0x0d, 0, 0x18, 0, 0, 0, 0, 0x2c, 0x00],
        &["DefineMission"],
        &[],
    );
    let error = expect_error(&unit_code, ExecutionLimits::default());

    assert_eq!(error.kind(), BootstrapErrorKind::UnitUsedAsValue);
    assert_eq!(error.pc(), Some(7));
}

#[test]
fn scalar_arithmetic_comparisons_and_string_concatenation_execute() {
    let add = parse_fixture(&[0x03, 6, 0x03, 7, 0x19, 0x00], &[], &[]);
    let (result, _) = execute(&add, "test/add.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("int add").result, Value::Int { value: 13 });

    let multiply = parse_fixture(&[0x05, 0, 0, 0x40, 0x40, 0x03, 3, 0x1b, 0x00], &[], &[]);
    let (result, _) = execute(&multiply, "test/mul.qvm", ExecutionLimits::default());

    assert_eq!(
        result.expect("float mul").result,
        Value::Float { value: 9.0 }
    );

    let compare = parse_fixture(&[0x03, 4, 0x03, 7, 0x26, 0x00], &[], &[]);
    let (result, _) = execute(&compare, "test/lt.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("int lt").result, Value::Int { value: 1 });

    let concat = parse_fixture(&[0x07, b'a', 0, 0x07, b'b', 0, 0x19, 0x00], &[], &[]);
    let (result, _) = execute(&concat, "test/concat.qvm", ExecutionLimits::default());

    assert_eq!(
        result.expect("string add").result,
        Value::String {
            text: "ab".to_owned()
        }
    );

    let logical = parse_fixture(&[0x10, 0x10, 0x22, 0x00], &[], &[]);
    let (result, _) = execute(&logical, "test/land.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("logical and").result, Value::Int { value: 1 });

    let divide = parse_fixture(&[0x03, 9, 0x0f, 0x1c, 0x00], &[], &[]);
    let error = expect_error(&divide, ExecutionLimits::default());

    assert_eq!(error.kind(), BootstrapErrorKind::DivisionByZero);
}

#[test]
fn conditional_branches_and_jsr_ret_execute() {
    // PUSH1; BF +6 (skipped); PUSH 99; BRA +2; PUSH 5; BRK
    let false_branch = parse_fixture(
        &[
            0x0f, 0x15, 7, 0, 0, 0, 0x03, 99, 0x14, 2, 0, 0, 0, 0x03, 5, 0x00,
        ],
        &[],
        &[],
    );
    let (result, _) = execute(&false_branch, "test/bf.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("bf").result, Value::Int { value: 5 });

    // JSR over a return block: PUSH 7; JSR +4; BRA +2; PUSH 3; RET ... simpler:
    // PUSH 7; JSR +1? use layout: 0: PUSH 7, 2: JSR +4, 7: BRK, 8: PUSH 1, 10: ADD, 11: RET
    // target 8 = 2 + 5 + 1? JSR relative is from next instruction (7); target 8 => rel 1.
    let jsr = parse_fixture(
        &[0x03, 7, 0x17, 1, 0, 0, 0, 0x00, 0x10, 0x19, 0x13],
        &[],
        &[],
    );
    let (result, _) = execute(&jsr, "test/jsr.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("jsr").result, Value::Int { value: 8 });

    let blk = parse_fixture(&[0x2f, 2, 0, 0, 0, 0xaa, 0xbb, 0x0f, 0x00], &[], &[]);
    let (result, _) = execute(&blk, "test/blk.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("blk").result, Value::Int { value: 0 });
}

#[test]
fn assign_writes_and_reads_script_symbols() {
    // Identifiers: [x]. PUSHIIB 0; PUSH 41; ASSIGN; PUSHIIB 0; PLUS; BRK
    let bytes = parse_fixture(&[0x0d, 0, 0x03, 41, 0x2a, 0x0d, 0, 0x2b, 0x00], &["x"], &[]);
    let (result, host) = execute(&bytes, "test/assign.qvm", ExecutionLimits::default());

    assert_eq!(result.expect("assign").result, Value::Int { value: 41 });
    assert_eq!(host.symbol_value("x"), Some(Value::Int { value: 41 }));

    let unknown = parse_fixture(&[0x0d, 0, 0x2b, 0x00], &["missing"], &[]);
    let error = expect_error(&unknown, ExecutionLimits::default());

    assert_eq!(error.kind(), BootstrapErrorKind::UnknownSymbol);
}

#[derive(Default)]
struct LazyHost {
    order: Vec<String>,
}

impl crate::VmHost for LazyHost {
    fn call(
        &mut self,
        _script: &str,
        _pc: usize,
        name: &str,
        arguments: &mut crate::VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        self.order.push(name.to_owned());

        if name == "Outer" {
            assert_eq!(arguments.len(), 2);

            let second = arguments.evaluate(self, 1)?;

            self.order.push(format!("arg1={second}"));

            let first = arguments.evaluate(self, 0)?;

            self.order.push(format!("arg0={first}"));

            return Ok(Value::Int { value: 1 });
        }

        Ok(Value::Int { value: 0 })
    }

    fn read_symbol(&mut self, _name: &str) -> Result<Option<Value>, BootstrapError> {
        Ok(None)
    }

    fn write_symbol(&mut self, _name: &str, value: Value) -> Result<Value, BootstrapError> {
        Ok(value)
    }

    fn callback_count(&self) -> usize {
        self.order.len()
    }
}

pub(crate) fn lazy_argument_code() -> Vec<u8> {
    let mut code = vec![0x0d, 0, 0x18];

    code.extend_from_slice(&2u32.to_le_bytes());
    code.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);

    let call_pc = 2usize;
    let branch_pc = code.len();

    code.extend_from_slice(&[0x14, 0, 0, 0, 0]);

    let mut offsets = Vec::new();

    for (inner, result) in [(1u8, 1u8), (2u8, 2u8)] {
        offsets.push(code.len() as u32);
        code.extend_from_slice(&[0x0d, inner, 0x18, 0, 0, 0, 0, 0x12, 0x03, result, 0x00]);
    }

    let target = code.len() as u32;
    let rel = target as i32 - (branch_pc + 5) as i32;

    code[branch_pc + 1..branch_pc + 5].copy_from_slice(&rel.to_le_bytes());

    for (slot, offset) in offsets.iter().enumerate() {
        let at = call_pc + 5 + slot * 4;

        code[at..at + 4].copy_from_slice(&offset.to_le_bytes());
    }

    code.push(0x00);

    code
}

#[test]
fn callbacks_can_evaluate_arguments_lazily_in_requested_order() {
    let bytes = parse_fixture(&lazy_argument_code(), &["Outer", "InnerA", "InnerB"], &[]);
    let file = QvmFile::parse(&bytes).expect("valid fixture");
    let mut host = LazyHost::default();
    let result = Interpreter::new().run_with_host("test/lazy.qvm", &file, &mut host);

    result.expect("lazy run");

    assert_eq!(
        host.order,
        vec!["Outer", "InnerB", "arg1=2", "InnerA", "arg0=1"]
    );
}

#[test]
fn corpus_opcode_union_executes_without_unsupported_opcodes() {
    let pushes = [
        0x02, 0x0f, 0, 0, 0, 0x03, 2, 0x04, 3, 0, 0x05, 0, 0, 0x20, 0x40, 0x06, 4, 0, 0, 0, 0x09,
        0, 0x0a, 0, 0, 0x0d, 0, 0x0f, 0x10, 0x12, 0x14, 0, 0, 0, 0, 0x15, 0, 0, 0, 0, 0x00,
    ];
    let bytes = parse_fixture(&pushes, &["id"], &["text"]);
    let (result, _) = execute(&bytes, "test/pushes.qvm", ExecutionLimits::default());

    result.expect("push, branch and pop opcodes execute");

    for opcode in [0x19_u8, 0x1b, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28] {
        let code = [0x0f, 0x10, opcode, 0x00];
        let bytes = parse_fixture(&code, &[], &[]);
        let (result, _) = execute(&bytes, "test/binary.qvm", ExecutionLimits::default());

        result.expect("corpus binary opcode executes");
    }

    let cases: [(&[u8], &[&str]); 3] = [
        (&[0x03, 5, 0x2c, 0x00], &[]),
        (&[0x0f, 0x2e, 0x00], &[]),
        (&[0x0d, 0, 0x03, 41, 0x2a, 0x00], &["x"]),
    ];

    for (code, identifiers) in cases {
        let bytes = parse_fixture(code, identifiers, &[]);
        let (result, _) = execute(&bytes, "test/unary.qvm", ExecutionLimits::default());

        result.expect("unary or assignment opcode executes");
    }

    let call = build_call_script(0, &[]);
    let bytes = parse_fixture(&call, &["DefineMission"], &[]);
    let (result, _) = execute(&bytes, "test/call.qvm", ExecutionLimits::default());

    result.expect("call executes");
}
