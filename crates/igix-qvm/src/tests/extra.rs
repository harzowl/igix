//! Lazy callback ordering and opcode-union execution tests.

use super::*;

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
