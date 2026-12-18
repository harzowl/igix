//! Unit tests for ILFF container and resource-archive parsing.

use igix_test_support::write_u32_le;

use super::{
    ArchiveValue, IlffErrorKind, IlffFile, IlffForm, ResourceArchive, ResourceArchiveErrorKind,
};

fn align_up(offset: usize, alignment: usize) -> usize {
    (offset + alignment - 1) & !(alignment - 1)
}

fn build_ilff(alignment: u32, form: &[u8; 4], chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let start = align_up(20, alignment as usize);
    let mut positions = Vec::new();
    let mut payload_offsets = Vec::new();
    let mut position = start;

    for (_, payload) in chunks {
        position = align_up(position, 4);
        positions.push(position);
        payload_offsets.push(position + 16);
        position = align_up(position + 16 + payload.len(), 4);
    }

    let root_size = position.max(start);
    let mut bytes = vec![0_u8; root_size];

    bytes[0..4].copy_from_slice(b"ILFF");
    write_u32_le(&mut bytes, 4, root_size as u32);
    write_u32_le(&mut bytes, 8, alignment);
    bytes[16..20].copy_from_slice(form);

    for (index, (tag, payload)) in chunks.iter().enumerate() {
        let chunk_start = positions[index];
        let payload_offset = payload_offsets[index];
        let next_start = positions.get(index + 1).copied();

        bytes[chunk_start..chunk_start + 4].copy_from_slice(*tag);
        write_u32_le(&mut bytes, chunk_start + 4, payload.len() as u32);
        write_u32_le(&mut bytes, chunk_start + 8, 4);
        write_u32_le(
            &mut bytes,
            chunk_start + 12,
            next_start.map_or(0, |next| (next - chunk_start) as u32),
        );
        bytes[payload_offset..payload_offset + payload.len()].copy_from_slice(payload);
    }

    bytes
}

fn archive_bytes(entries: &[(&str, &[u8; 4], &[u8])]) -> Vec<u8> {
    let names: Vec<Vec<u8>> = entries
        .iter()
        .map(|(name, _, _)| {
            let mut bytes = name.as_bytes().to_vec();

            bytes.push(0);

            bytes
        })
        .collect();
    let mut chunks: Vec<(&[u8; 4], &[u8])> = Vec::new();

    for (index, (_, tag, payload)) in entries.iter().enumerate() {
        chunks.push((b"NAME", names[index].as_slice()));
        chunks.push((tag, payload));
    }

    build_ilff(4, b"IRES", &chunks)
}

#[test]
fn container_parses_alignment_four_and_preserves_unknown_chunks() {
    let bytes = build_ilff(
        4,
        b"IRES",
        &[(b"NAME", b"LOCAL:test\0"), (b"ZZZZ", &[1, 2, 3, 4, 5])],
    );
    let file = IlffFile::parse(&bytes).expect("valid ILFF");

    assert_eq!(file.root_alignment(), 4);
    assert_eq!(file.form(), IlffForm::Resources);
    assert_eq!(file.chunks().len(), 2);
    assert_eq!(file.chunks()[0].tag().as_bytes(), b"NAME");
    assert_eq!(file.chunks()[1].tag().as_bytes(), b"ZZZZ");
    assert_eq!(file.chunks()[1].payload(), &[1, 2, 3, 4, 5]);
    assert_eq!(file.bytes(), bytes.as_slice());
}

#[test]
fn container_handles_alignment_thirty_two_and_extension_padding() {
    let bytes = build_ilff(32, b"FONT", &[(b"FNTH", &[9; 7])]);
    let file = IlffFile::parse(&bytes).expect("valid aligned ILFF");

    assert_eq!(file.root_alignment(), 32);
    assert_eq!(file.form(), IlffForm::Font);
    assert_eq!(file.chunks()[0].header_offset(), 32);
    assert_eq!(file.chunks()[0].payload(), &[9; 7]);
    assert_eq!(file.root_trailing(), &[0]);
}

#[test]
fn container_rejects_bad_magic_short_input_and_bad_root_fields() {
    assert_eq!(
        IlffFile::parse(b"ILF").expect_err("short").kind(),
        IlffErrorKind::TooShort
    );
    assert_eq!(
        IlffFile::parse(b"NOPE").expect_err("magic").kind(),
        IlffErrorKind::BadMagic
    );

    let mut bad_size = build_ilff(4, b"IRES", &[(b"BODY", b"x")]);

    write_u32_le(&mut bad_size, 4, 1);

    assert_eq!(
        IlffFile::parse(&bad_size).expect_err("size").kind(),
        IlffErrorKind::InvalidRootSize
    );

    let mut bad_alignment = build_ilff(4, b"IRES", &[(b"BODY", b"x")]);

    write_u32_le(&mut bad_alignment, 8, 3);

    assert_eq!(
        IlffFile::parse(&bad_alignment)
            .expect_err("alignment")
            .kind(),
        IlffErrorKind::InvalidAlignment
    );

    let bad_form = build_ilff(4, b"NOPE", &[(b"BODY", b"x")]);

    assert_eq!(
        IlffFile::parse(&bad_form).expect_err("form").kind(),
        IlffErrorKind::UnsupportedForm
    );
}

#[test]
fn container_rejects_invalid_chunk_bounds() {
    let valid = build_ilff(4, b"IRES", &[(b"BODY", b"x"), (b"CSTR", b"y")]);
    let mut payload_out = valid.clone();

    write_u32_le(&mut payload_out, 20 + 4, 1000);

    assert_eq!(
        IlffFile::parse(&payload_out).expect_err("payload").kind(),
        IlffErrorKind::InvalidPayloadBounds
    );

    let mut next_out = valid.clone();

    write_u32_le(&mut next_out, 20 + 12, 1000);

    assert_eq!(
        IlffFile::parse(&next_out).expect_err("next").kind(),
        IlffErrorKind::InvalidNextOffset
    );

    let mut truncated = valid;

    let truncated_len = truncated.len() - 1;

    truncated.truncate(truncated_len);

    assert_eq!(
        IlffFile::parse(&truncated).expect_err("truncated").kind(),
        IlffErrorKind::InvalidChunkHeader
    );
}

#[test]
fn resource_archive_pairs_names_with_all_value_kinds() {
    let bytes = archive_bytes(&[
        ("LOCAL:models/a.mef", b"BODY", &[1, 2, 3]),
        ("LOCAL:name", b"CSTR", b"hello"),
        ("LOCAL:paths", b"PATH", b"a;b"),
        ("LOCAL:other", b"ZZZZ", &[7]),
    ]);
    let archive = ResourceArchive::parse(&bytes).expect("valid archive");

    assert_eq!(archive.entries().len(), 4);
    assert_eq!(archive.entries()[0].name(), "LOCAL:models/a.mef");
    assert_eq!(
        archive.entries()[0].value().as_body(),
        Some([1_u8, 2, 3].as_slice())
    );
    assert_eq!(
        archive.entries()[1].value(),
        ArchiveValue::CStr { data: b"hello" }
    );
    assert_eq!(
        archive.entries()[2].value(),
        ArchiveValue::PathList { data: b"a;b" }
    );
    assert_eq!(archive.entries()[3].value().raw_bytes(), &[7]);
    assert!(archive.get("LOCAL:paths").is_some());
    assert!(archive.get("missing").is_none());
}

#[test]
fn resource_archive_rejects_malformed_entries() {
    let orphan = build_ilff(4, b"IRES", &[(b"BODY", b"x")]);

    assert_eq!(
        ResourceArchive::parse(&orphan).expect_err("orphan").kind(),
        ResourceArchiveErrorKind::MissingName
    );

    let no_nul = build_ilff(4, b"IRES", &[(b"NAME", b"LOCAL:x"), (b"BODY", b"x")]);

    assert_eq!(
        ResourceArchive::parse(&no_nul)
            .expect_err("terminator")
            .kind(),
        ResourceArchiveErrorKind::MissingTerminator
    );

    let empty = build_ilff(4, b"IRES", &[(b"NAME", b"\0"), (b"BODY", b"x")]);

    assert_eq!(
        ResourceArchive::parse(&empty).expect_err("empty").kind(),
        ResourceArchiveErrorKind::EmptyName
    );

    let two_names = build_ilff(
        4,
        b"IRES",
        &[(b"NAME", b"a\0"), (b"NAME", b"b\0"), (b"BODY", b"x")],
    );

    assert_eq!(
        ResourceArchive::parse(&two_names)
            .expect_err("names")
            .kind(),
        ResourceArchiveErrorKind::NameWithoutValue
    );

    let dangling = build_ilff(4, b"IRES", &[(b"NAME", b"a\0")]);

    assert_eq!(
        ResourceArchive::parse(&dangling)
            .expect_err("dangling")
            .kind(),
        ResourceArchiveErrorKind::NameWithoutValue
    );
}

#[test]
fn font_container_is_not_a_resource_archive() {
    let font = build_ilff(4, b"FONT", &[(b"FNTH", &[0; 24])]);

    assert_eq!(
        ResourceArchive::parse(&font).expect_err("font").kind(),
        ResourceArchiveErrorKind::NotResourceArchive
    );
}
