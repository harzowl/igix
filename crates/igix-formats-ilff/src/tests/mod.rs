//! Unit tests for ILFF container and resource-archive parsing.

use igix_test_support::{
    IlffArchiveEntry, IlffChunkFixture, build_ilff_archive, build_ilff_container as build_ilff,
    write_u32_le,
};

use super::{
    ArchiveValue, IlffContainer, IlffErrorKind, IlffFile, IlffForm, ResourceArchive,
    ResourceArchiveErrorKind,
};

/// Builds one synthetic ILFF chunk fixture from a tag and payload slice.
fn chunk<'a>(tag: &'a [u8], payload: &'a [u8]) -> IlffChunkFixture<'a> {
    IlffChunkFixture::new(tag, payload)
}

/// Builds one synthetic resource-archive entry from a name, tag and payload.
fn entry<'a>(name: &'a str, tag: &'a [u8], payload: &'a [u8]) -> IlffArchiveEntry<'a> {
    IlffArchiveEntry::new(name, tag, payload)
}

#[test]
fn container_parses_alignment_four_and_preserves_unknown_chunks() {
    let bytes = build_ilff(
        4,
        b"IRES",
        &[
            chunk(b"NAME", b"LOCAL:test\0"),
            chunk(b"ZZZZ", &[1, 2, 3, 4, 5]),
        ],
    );
    let file = IlffFile::parse(&bytes).expect("valid ILFF");

    assert_eq!(file.root_alignment(), 4);
    assert_eq!(file.form(), IlffForm::Resources);
    assert_eq!(file.chunks().len(), 2);
    assert!(file.chunks()[0].tag().matches(b"NAME"));
    assert!(file.chunks()[1].tag().matches(b"ZZZZ"));
    assert_eq!(file.chunks()[1].payload(), &[1, 2, 3, 4, 5]);
    assert_eq!(file.bytes(), bytes.as_slice());
}

#[test]
fn container_handles_alignment_thirty_two_and_extension_padding() {
    let bytes = build_ilff(32, b"FONT", &[chunk(b"FNTH", &[9; 7])]);
    let file = IlffFile::parse(&bytes).expect("valid aligned ILFF");

    assert_eq!(file.root_alignment(), 32);
    assert_eq!(file.form(), IlffForm::Font);
    assert_eq!(file.chunks()[0].header_offset(), 32);
    assert_eq!(file.chunks()[0].payload(), &[9; 7]);
    assert_eq!(file.root_trailing(), &[0]);
}

#[test]
fn generic_container_preserves_unrecognised_form_bytes() {
    let bytes = build_ilff(4, b"OCEM", &[chunk(b"HSEM", &[1, 2, 3])]);
    let container = IlffContainer::parse(&bytes).expect("generic container");

    assert!(container.form_bytes().matches(b"OCEM"));
    assert!(container.chunks()[0].tag().matches(b"HSEM"));
    assert_eq!(container.chunks()[0].payload(), &[1, 2, 3]);
}

#[test]
fn container_rejects_bad_magic_short_input_and_bad_root_fields() {
    assert_eq!(
        IlffFile::parse(b"ILF").expect_err("short").kind(),
        IlffErrorKind::TooShort
    );

    let mut bad_magic = build_ilff(4, b"IRES", &[]);

    bad_magic[..4].copy_from_slice(b"NOPE");

    assert_eq!(
        IlffFile::parse(&bad_magic).expect_err("magic").kind(),
        IlffErrorKind::BadMagic
    );

    let mut bad_size = build_ilff(4, b"IRES", &[chunk(b"BODY", b"x")]);

    write_u32_le(&mut bad_size, 4, 1);

    assert_eq!(
        IlffFile::parse(&bad_size).expect_err("size").kind(),
        IlffErrorKind::InvalidRootSize
    );

    let mut bad_alignment = build_ilff(4, b"IRES", &[chunk(b"BODY", b"x")]);

    write_u32_le(&mut bad_alignment, 8, 3);

    assert_eq!(
        IlffFile::parse(&bad_alignment)
            .expect_err("alignment")
            .kind(),
        IlffErrorKind::InvalidAlignment
    );

    let bad_form = build_ilff(4, b"NOPE", &[chunk(b"BODY", b"x")]);

    assert_eq!(
        IlffFile::parse(&bad_form).expect_err("form").kind(),
        IlffErrorKind::UnsupportedForm
    );
}

#[test]
fn container_rejects_invalid_chunk_bounds() {
    let valid = build_ilff(4, b"IRES", &[chunk(b"BODY", b"x"), chunk(b"CSTR", b"y")]);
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

    let mut short_header = valid;

    write_u32_le(&mut short_header, 4, 28);

    assert_eq!(
        IlffFile::parse(&short_header)
            .expect_err("short header")
            .kind(),
        IlffErrorKind::InvalidChunkHeader
    );
}

#[test]
fn resource_archive_pairs_names_with_all_value_kinds() {
    let bytes = build_ilff_archive(&[
        entry("LOCAL:models/a.mef", b"BODY", &[1, 2, 3]),
        entry("LOCAL:name", b"CSTR", b"hello"),
        entry("LOCAL:paths", b"PATH", b"a;b"),
        entry("LOCAL:other", b"ZZZZ", &[7]),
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
    let orphan = build_ilff(4, b"IRES", &[chunk(b"BODY", b"x")]);

    assert_eq!(
        ResourceArchive::parse(&orphan).expect_err("orphan").kind(),
        ResourceArchiveErrorKind::MissingName
    );

    let no_nul = build_ilff(
        4,
        b"IRES",
        &[chunk(b"NAME", b"LOCAL:x"), chunk(b"BODY", b"x")],
    );

    assert_eq!(
        ResourceArchive::parse(&no_nul)
            .expect_err("terminator")
            .kind(),
        ResourceArchiveErrorKind::MissingTerminator
    );

    let empty = build_ilff(4, b"IRES", &[chunk(b"NAME", b"\0"), chunk(b"BODY", b"x")]);

    assert_eq!(
        ResourceArchive::parse(&empty).expect_err("empty").kind(),
        ResourceArchiveErrorKind::EmptyName
    );

    let two_names = build_ilff(
        4,
        b"IRES",
        &[
            chunk(b"NAME", b"a\0"),
            chunk(b"NAME", b"b\0"),
            chunk(b"BODY", b"x"),
        ],
    );

    assert_eq!(
        ResourceArchive::parse(&two_names)
            .expect_err("names")
            .kind(),
        ResourceArchiveErrorKind::NameWithoutValue
    );

    let dangling = build_ilff(4, b"IRES", &[chunk(b"NAME", b"a\0")]);

    assert_eq!(
        ResourceArchive::parse(&dangling)
            .expect_err("dangling")
            .kind(),
        ResourceArchiveErrorKind::NameWithoutValue
    );
}

#[test]
fn font_container_is_not_a_resource_archive() {
    let font = build_ilff(4, b"FONT", &[chunk(b"FNTH", &[0; 24])]);

    assert_eq!(
        ResourceArchive::parse(&font).expect_err("font").kind(),
        ResourceArchiveErrorKind::NotResourceArchive
    );
}
