//! Unit tests for the bootstrap QVM interpreter and recording host.

use igix_formats_qvm::QvmFile;
use igix_test_support::build_qvm_file;

use crate::{
    BootstrapError, BootstrapErrorKind, CallbackKind, ExecutionLimits, ExecutionSummary,
    Interpreter, RecordingHost, Value,
};

fn build_call_script(identifier_index: u8, argument_blocks: &[Vec<u8>]) -> Vec<u8> {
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

fn parse_fixture(code: &[u8], identifiers: &[&str], strings: &[&str]) -> Vec<u8> {
    build_qvm_file(code, identifiers, strings)
}

fn execute(
    bytes: &[u8],
    script: &str,
    limits: ExecutionLimits,
) -> (Result<ExecutionSummary, BootstrapError>, RecordingHost) {
    let file = QvmFile::parse(bytes).expect("valid QVM fixture");
    let mut host = RecordingHost::new();
    let result = Interpreter::with_limits(limits).run(script, &file, &mut host);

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
    assert_eq!(host.calls().len(), 1);

    let call = &host.calls()[0];

    assert_eq!(call.script, "missions/location0/level1/mission.qvm");
    assert_eq!(call.pc, 2);
    assert_eq!(call.callback, CallbackKind::DefineMission);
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
fn each_recording_callback_name_maps_to_its_kind() {
    let names = [
        "DefineMission",
        "Task_DeclareParameters",
        "Task_New",
        "CreateTerrainTileMap",
        "CreateTerrainMaterial",
        "DefineMagicObj",
    ];
    let expected = [
        CallbackKind::DefineMission,
        CallbackKind::TaskDeclareParameters,
        CallbackKind::TaskNew,
        CallbackKind::CreateTerrainTileMap,
        CallbackKind::CreateTerrainMaterial,
        CallbackKind::DefineMagicObj,
    ];

    for (index, expected_kind) in expected.iter().enumerate() {
        let code = build_call_script(index as u8, &[]);
        let bytes = parse_fixture(&code, &names, &[]);
        let (result, host) = execute(&bytes, "test/all.qvm", ExecutionLimits::default());

        result.expect("callback recorded");
        assert_eq!(host.calls()[0].callback, *expected_kind);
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
fn unsupported_opcodes_and_stack_errors_fail_with_script_pc() {
    let unsupported = parse_fixture(&[0x15, 0, 0, 0, 0], &[], &[]);
    let error = expect_error(&unsupported, ExecutionLimits::default());

    assert_eq!(error.kind(), BootstrapErrorKind::UnsupportedOpcode);
    assert_eq!(error.script(), "test/script.qvm");
    assert_eq!(error.pc(), Some(0));
    assert!(error.reason().contains("BF"));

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
