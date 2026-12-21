//! Valid container and all-opcode decoding tests for QVM v8.

use std::collections::BTreeSet;

use crate::{Opcode, Operand, QvmFile};

use super::{build_qvm, build_qvm_raw};

fn opcode_code() -> Vec<u8> {
    let mut code = Vec::new();

    for byte in 0_u8..=0x2f {
        match byte {
            0x00 | 0x01 | 0x0f..=0x13 | 0x19..=0x2e => code.push(byte),
            0x02 => code.extend_from_slice(&[0x02, 1, 2, 3, 4]),
            0x03 => code.extend_from_slice(&[0x03, 0xfe]),
            0x04 => code.extend_from_slice(&[0x04, 0x34, 0x12]),
            0x05 => {
                code.push(0x05);
                code.extend_from_slice(&1.5_f32.to_le_bytes());
            }
            0x06 => {
                code.push(0x06);
                code.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
            }
            0x07 => code.extend_from_slice(&[0x07, b'i', b'n', 0]),
            0x08 => code.extend_from_slice(&[0x08, 0, 0, 0, 0]),
            0x09 => code.extend_from_slice(&[0x09, 0]),
            0x0a => code.extend_from_slice(&[0x0a, 0, 0]),
            0x0b => code.extend_from_slice(&[0x0b, b'i', 0]),
            0x0c => code.extend_from_slice(&[0x0c, 0, 0, 0, 0]),
            0x0d => code.extend_from_slice(&[0x0d, 0]),
            0x0e => code.extend_from_slice(&[0x0e, 0, 0]),
            0x14..=0x17 => code.extend_from_slice(&[byte, 0, 0, 0, 0]),
            0x18 => code.extend_from_slice(&[0x18, 1, 0, 0, 0, 0, 0, 0, 0]),
            0x2f => code.extend_from_slice(&[0x2f, 2, 0, 0, 0, 0xaa, 0xbb]),
            _ => unreachable!("opcode 0x{byte:02x}"),
        }
    }

    code
}

fn opcode_fixture() -> Vec<u8> {
    build_qvm(&opcode_code(), &["id0", "TRUE"], &["str0"])
}

fn find(file: &QvmFile<'_>, opcode: Opcode) -> usize {
    file.instructions()
        .iter()
        .position(|instruction| instruction.opcode() == opcode)
        .expect("requested opcode decoded")
}

#[test]
fn file_decodes_every_opcode_with_header_and_tables() {
    let code = opcode_code();
    let bytes = build_qvm(&code, &["id0", "TRUE"], &["str0"]);
    let file = QvmFile::parse(&bytes).expect("valid QVM fixture");

    assert_eq!(file.bytes(), bytes.as_slice());
    assert_eq!(file.header_bytes(), &bytes[..60]);
    assert_eq!(file.header().version(), 8);
    assert_eq!(file.header().layout_field(), 5);
    assert_eq!(file.identifiers().entries(), &["id0", "TRUE"]);
    assert_eq!(file.strings().entries(), &["str0"]);
    assert_eq!(file.code(), code.as_slice());
    assert_eq!(file.trailing(), &[] as &[u8]);
    assert_eq!(file.instructions().len(), 48);
    assert_eq!(file.header().identifier_data_offset(), 68);
    assert_eq!(file.header().identifier_table_byte_len(), 8);

    let observed: BTreeSet<u8> = file
        .instructions()
        .iter()
        .map(|instruction| instruction.opcode().byte())
        .collect();

    assert_eq!(observed.len(), 48);

    for instruction in file.instructions() {
        assert!(!instruction.to_string().is_empty());
        assert_eq!(
            instruction.next_pc(),
            instruction.pc() + instruction.length()
        );
        assert_eq!(instruction.raw()[0], instruction.opcode().byte());
    }

    assert_eq!(file.disassembly().len(), 48);
    assert_eq!(file.header().stack_words_default(), 0);
    assert_eq!(file.header().globals_words_default(), 0);
    assert_eq!(
        file.header().fields().core.magic,
        u32::from_le_bytes(*b"LOOP")
    );
    assert_eq!(file.header().fields().core.version, 8);
}

/// Asserts inline and indexed text operands decode to their constructed values.
fn assert_text_operands(file: &QvmFile<'_>) {
    assert_eq!(
        file.instructions()[find(file, Opcode::PushS)].operand(),
        &Operand::InlineString {
            text: "in".to_owned(),
        }
    );
    assert_eq!(
        file.instructions()[find(file, Opcode::PushI)].operand(),
        &Operand::InlineIdentifier {
            text: "i".to_owned(),
        }
    );
    assert_eq!(
        file.instructions()[find(file, Opcode::PushIiB)].operand(),
        &Operand::IdentifierIndex {
            index: 0,
            text: "id0".to_owned(),
        }
    );
    assert_eq!(
        file.instructions()[find(file, Opcode::PushSi)].operand(),
        &Operand::StringIndex {
            index: 0,
            text: "str0".to_owned(),
        }
    );
}

/// Asserts byte, word and double-word operands decode to their constructed values.
fn assert_integer_operands(file: &QvmFile<'_>) {
    assert_eq!(
        file.instructions()[find(file, Opcode::PushB)].operand(),
        &Operand::PushByte { value: -2 }
    );
    assert_eq!(
        file.instructions()[find(file, Opcode::PushW)].operand(),
        &Operand::PushWord { value: 0x1234 }
    );
    assert_eq!(
        file.instructions()[find(file, Opcode::Push)].operand(),
        &Operand::Push { value: 0x0403_0201 }
    );
}

#[test]
fn scalar_and_text_operands_match_constructed_encodings() {
    let bytes = opcode_fixture();
    let file = QvmFile::parse(&bytes).expect("valid QVM fixture");
    let push = &file.instructions()[find(&file, Opcode::PushF)];
    let expected_bits = 1.5_f32.to_bits();

    assert_eq!(
        push.operand(),
        &Operand::PushFloat {
            bits: expected_bits,
            value: 1.5,
        }
    );
    assert_text_operands(&file);
    assert_integer_operands(&file);
}

#[test]
fn branch_call_and_block_operands_match_constructed_encodings() {
    let bytes = opcode_fixture();
    let file = QvmFile::parse(&bytes).expect("valid QVM fixture");
    let branch_index = find(&file, Opcode::Bra);
    let branch = &file.instructions()[branch_index];

    assert_eq!(
        branch.operand(),
        &Operand::Branch {
            displacement: 0,
            target: branch.pc() + 5,
        }
    );

    let call = &file.instructions()[find(&file, Opcode::Call)];

    assert_eq!(
        call.operand(),
        &Operand::Call {
            arg_count: 1,
            arg_addresses: vec![0],
        }
    );

    let block = &file.instructions()[find(&file, Opcode::Blk)];

    assert_eq!(block.operand(), &Operand::Block { payload_length: 2 });
    assert_eq!(block.length(), 7);
}

#[test]
fn latin1_text_trailing_bytes_and_empty_code_parse() {
    let bytes = build_qvm_raw(&[0x07, 0xe9, 0], &[&[b'i', 0xe9]], &[&[b's', 0xe9]]);
    let file = QvmFile::parse(&bytes).expect("latin1 fixture");

    assert_eq!(file.identifiers().get(0), Some("ié"));
    assert_eq!(file.strings().get(0), Some("sé"));
    assert_eq!(
        file.instructions()[0].operand(),
        &Operand::InlineString {
            text: "é".to_owned()
        }
    );

    let mut trailing_bytes = build_qvm(&[0x00], &["id0"], &["str0"]);
    let code_end = trailing_bytes.len();

    trailing_bytes.extend_from_slice(&[9, 8]);

    let parsed = QvmFile::parse(&trailing_bytes).expect("trailing fixture");

    assert_eq!(parsed.trailing(), &[9, 8]);
    assert_eq!(
        parsed.header().code_offset() + parsed.header().code_size(),
        code_end
    );

    let empty = build_qvm(&[], &["id0"], &["str0"]);
    let empty_file = QvmFile::parse(&empty).expect("empty code");

    assert!(empty_file.instructions().is_empty());
    assert!(empty_file.disassembly().is_empty());
    assert_eq!(empty_file.identifiers().len(), 1);
    assert!(!empty_file.identifiers().is_empty());
    assert_eq!(empty_file.identifiers().table_byte_len(), 4);
    assert_eq!(empty_file.identifiers().data_byte_len(), 4);
    assert_eq!(
        empty_file.strings().table_offset(),
        empty_file.identifiers().data_offset() + 4
    );
}
