//! Malformed QVM header, table and instruction rejection tests.

use igix_test_support::write_u32_le;

use crate::{QvmErrorKind, QvmFile};

use super::build_qvm;

fn expect_code_error(code: &[u8], expected: QvmErrorKind) {
    let bytes = build_qvm(code, &["id0", "id1"], &["str0"]);

    match QvmFile::parse(&bytes) {
        Ok(_) => panic!("expected QVM error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

/// Asserts overwriting one header word in a valid QVM fails with the expected error kind.
fn expect_header_word_error(
    valid: &[u8],
    offset: usize,
    value: u32,
    message: &str,
    expected: QvmErrorKind,
) {
    let mut mutated = valid.to_vec();

    write_u32_le(&mut mutated, offset, value);
    assert_eq!(
        QvmFile::parse(&mutated).expect_err(message).kind(),
        expected
    );
}

/// Asserts a valid QVM with overlapping data sections is rejected.
fn expect_section_overlap_error(valid: &[u8]) {
    let mut section_overlap = valid.to_vec();

    write_u32_le(&mut section_overlap, 28, 60);
    write_u32_le(&mut section_overlap, 36, 4);
    assert_eq!(
        QvmFile::parse(&section_overlap)
            .expect_err("overlap")
            .kind(),
        QvmErrorKind::OverlappingSections
    );
}

#[test]
fn header_versions_ranges_and_sections_are_validated() {
    assert_eq!(
        QvmFile::parse(&[0_u8; 59]).expect_err("short").kind(),
        QvmErrorKind::TooShort
    );

    let valid = build_qvm(&[0x00], &["id0"], &["str0"]);

    let mut bad_magic = valid.clone();

    bad_magic[0] = b'X';
    assert_eq!(
        QvmFile::parse(&bad_magic).expect_err("magic").kind(),
        QvmErrorKind::BadMagic
    );

    expect_header_word_error(&valid, 4, 7, "version", QvmErrorKind::UnsupportedVersion);
    expect_header_word_error(&valid, 8, 4, "layout", QvmErrorKind::UnsupportedLayoutField);
    expect_header_word_error(&valid, 48, 9999, "range", QvmErrorKind::SectionOutOfBounds);
    expect_header_word_error(&valid, 44, 0, "header", QvmErrorKind::SectionOverlapsHeader);

    expect_section_overlap_error(&valid);
}

#[test]
fn table_alignment_offsets_and_terminators_are_validated() {
    let valid = build_qvm(&[0x00], &["id0"], &["str0"]);

    let mut unaligned = valid.clone();

    write_u32_le(&mut unaligned, 20, 3);
    assert_eq!(
        QvmFile::parse(&unaligned).expect_err("align").kind(),
        QvmErrorKind::InvalidTableAlignment
    );

    let mut outside = valid.clone();

    write_u32_le(&mut outside, 60, 9999);
    assert_eq!(
        QvmFile::parse(&outside).expect_err("offset").kind(),
        QvmErrorKind::TableOffsetOutOfRange
    );

    let mut unterminated = valid;

    unterminated[67] = b'X';
    assert_eq!(
        QvmFile::parse(&unterminated).expect_err("nul").kind(),
        QvmErrorKind::UnterminatedTableString
    );
}

#[test]
fn instruction_operands_reject_truncation_ranges_and_unknowns() {
    expect_code_error(&[0xff], QvmErrorKind::UnsupportedOpcode);
    expect_code_error(&[0x02, 1, 2], QvmErrorKind::TruncatedInstruction);
    expect_code_error(&[0x07, b'a'], QvmErrorKind::UnterminatedStringOperand);
    expect_code_error(&[0x08, 5, 0, 0, 0], QvmErrorKind::TableIndexOutOfRange);
    expect_code_error(&[0x14, 100, 0, 0, 0], QvmErrorKind::InvalidBranchTarget);
    expect_code_error(
        &[0x14, 0x9c, 0xff, 0xff, 0xff],
        QvmErrorKind::InvalidBranchTarget,
    );
    expect_code_error(&[0x18, 1, 0, 1, 0], QvmErrorKind::InvalidCallArgumentCount);
    expect_code_error(&[0x18, 1, 0, 0, 0], QvmErrorKind::TruncatedCallTable);
    expect_code_error(
        &[0x18, 1, 0, 0, 0, 100, 0, 0, 0],
        QvmErrorKind::CallArgumentOutOfRange,
    );
    expect_code_error(&[0x2f, 5, 0, 0, 0, 1, 2], QvmErrorKind::InvalidBlockLength);
    expect_code_error(&[0x2f, 1, 2], QvmErrorKind::TruncatedInstruction);
}
