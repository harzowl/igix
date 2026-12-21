//! Synthetic unit tests for FORM/MTP package parsing.

use igix_test_support::write_u32_le;

use super::{MtpErrorKind, MtpForm, MtpPackage};

fn write_u32_be(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn push_chunk(bytes: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    bytes.extend_from_slice(tag);
    bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    bytes.extend_from_slice(payload);

    if payload.len() & 1 == 1 {
        bytes.push(0);
    }
}

fn name_list(names: &[&str]) -> Vec<u8> {
    let mut payload = Vec::new();

    payload.extend_from_slice(&(names.len() as u32).to_le_bytes());

    for name in names {
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }

    payload.push(0);

    payload
}

fn vnam_list(names: &[&str], counts: &[u32]) -> Vec<u8> {
    let mut payload = Vec::new();
    let mut offset = 0_u32;

    payload.extend_from_slice(&(names.len() as u32).to_le_bytes());

    for count in counts {
        payload.extend_from_slice(&offset.to_le_bytes());
        offset += 4 + 4 * count;
    }

    for name in names {
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }

    payload.push(0);

    payload
}

fn inst_records(records: &[(u32, &[u32])]) -> Vec<u8> {
    let mut payload = Vec::new();

    for (model_index, materials) in records {
        payload.extend_from_slice(&model_index.to_le_bytes());
        payload.extend_from_slice(&(materials.len() as u32).to_le_bytes());

        for material in *materials {
            payload.extend_from_slice(&material.to_le_bytes());
        }
    }

    payload
}

fn gtt_entries(entries: &[(i32, i32)]) -> Vec<u8> {
    let mut payload = Vec::new();

    payload.extend_from_slice(&(entries.len() as u32).to_le_bytes());

    for (texture, palette) in entries {
        payload.extend_from_slice(&texture.to_le_bytes());
        payload.extend_from_slice(&palette.to_le_bytes());
    }

    payload
}

fn build_package(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();

    for (tag, payload) in chunks {
        push_chunk(&mut body, tag, payload);
    }

    let mut bytes = Vec::new();

    bytes.extend_from_slice(b"FORM");
    bytes.extend_from_slice(&((body.len() + 4) as u32).to_be_bytes());
    bytes.extend_from_slice(b"MTP ");
    bytes.extend_from_slice(&body);

    bytes
}

fn standard_chunks() -> Vec<(&'static [u8; 4], Vec<u8>)> {
    vec![
        (b"MODS", name_list(&["alpha", "beta"])),
        (b"VNAM", vnam_list(&["alpha", "beta"], &[2, 1])),
        (b"INST", inst_records(&[(0, &[0, 2]), (1, &[1])])),
        (b"TEXF", name_list(&["tex_a", "tex_b", "tex_c"])),
        (b"PALF", 0_u32.to_le_bytes().to_vec()),
        (b"GTT ", gtt_entries(&[(0, -1), (1, -1), (2, -1)])),
        (b"ZZZZ", vec![1, 2, 3]),
    ]
}

fn expect_kind(bytes: &[u8], expected: MtpErrorKind) {
    match MtpPackage::parse(bytes) {
        Ok(_) => panic!("expected MTP error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn package_resolves_models_textures_and_preserves_unknown_chunks() {
    let bytes = build_package(&standard_chunks());
    let package = MtpPackage::parse(&bytes).expect("valid package");

    assert!(package.form().form_type().matches(b"MTP "));
    assert_eq!(package.form().chunks().len(), 7);
    assert!(package.form().chunks()[6].tag().matches(b"ZZZZ"));
    assert_eq!(package.form().chunks()[6].payload(), &[1, 2, 3]);
    assert_eq!(package.model_names(), &["alpha", "beta"]);
    assert_eq!(package.instance_names(), &["alpha", "beta"]);
    assert_eq!(package.vnam_offsets(), &[0, 12]);
    assert_eq!(package.texture_names(), &["tex_a", "tex_b", "tex_c"]);
    assert_eq!(package.material_table().len(), 3);
    assert_eq!(package.material_table()[0].texture_index(), 0);
    assert_eq!(package.material_table()[0].palette_index(), -1);
    assert_eq!(package.palette_count(), 0);
    assert_eq!(package.models().len(), 2);
    assert_eq!(
        package.textures_for_model("alpha"),
        Some(["tex_a", "tex_c"].as_slice())
    );
    assert_eq!(
        package.textures_for_model("beta"),
        Some(["tex_b"].as_slice())
    );
    assert!(package.textures_for_model("missing").is_none());
    assert_eq!(package.form().bytes(), bytes.as_slice());
}

#[test]
fn form_and_container_bounds_fail_with_structured_kinds() {
    assert_eq!(
        MtpForm::parse(b"FORM").expect_err("short").kind(),
        MtpErrorKind::TooShort
    );
    assert_eq!(
        MtpForm::parse(b"NOPE\x00\x00\x00\x00MTP ")
            .expect_err("magic")
            .kind(),
        MtpErrorKind::BadMagic
    );

    let valid = build_package(&standard_chunks());
    let mut bad_root = valid.clone();

    write_u32_be(&mut bad_root, 4, 0);

    expect_kind(&bad_root, MtpErrorKind::InvalidRootSize);

    let mut bad_form = valid.clone();

    bad_form[8..12].copy_from_slice(b"NOPE");

    expect_kind(&bad_form, MtpErrorKind::BadFormType);

    let mut trailing = valid.clone();

    trailing.push(0);

    expect_kind(&trailing, MtpErrorKind::TrailingRootData);

    let mut bad_chunk_size = valid;

    write_u32_be(&mut bad_chunk_size, 16, 999_999);

    expect_kind(&bad_chunk_size, MtpErrorKind::InvalidChunkBounds);
}

#[test]
fn required_chunks_and_list_layouts_are_validated() {
    let mut missing = standard_chunks();

    missing.retain(|(tag, _)| *tag != b"INST");
    expect_kind(&build_package(&missing), MtpErrorKind::MissingChunk);

    let mut duplicate = standard_chunks();

    duplicate.push((b"MODS", name_list(&["again"])));
    expect_kind(&build_package(&duplicate), MtpErrorKind::DuplicateChunk);

    let mut no_nul = standard_chunks();

    no_nul[0] = (b"MODS", [&2_u32.to_le_bytes()[..], b"abc"].concat());
    expect_kind(&build_package(&no_nul), MtpErrorKind::MissingTerminator);

    let mut empty_name = standard_chunks();

    empty_name[0] = (b"MODS", [&1_u32.to_le_bytes()[..], &[0]].concat());
    expect_kind(&build_package(&empty_name), MtpErrorKind::EmptyName);

    let mut bad_utf8 = standard_chunks();

    bad_utf8[0] = (b"MODS", [&1_u32.to_le_bytes()[..], &[0xff, 0]].concat());
    expect_kind(&build_package(&bad_utf8), MtpErrorKind::InvalidUtf8);

    let mut bad_padding = standard_chunks();

    let mut list = name_list(&["alpha"]);

    list.push(7);
    bad_padding[0] = (b"MODS", list);
    expect_kind(
        &build_package(&bad_padding),
        MtpErrorKind::InvalidListPadding,
    );
}

#[test]
fn mapping_indices_and_tables_fail_when_inconsistent() {
    let mut bad_vnam_table = standard_chunks();

    let mut payload = vnam_list(&["alpha", "beta"], &[2, 1]);

    write_u32_le(&mut payload, 8, 99);
    bad_vnam_table[1] = (b"VNAM", payload);
    expect_kind(
        &build_package(&bad_vnam_table),
        MtpErrorKind::InvalidVnamTable,
    );

    let mut bad_instance = standard_chunks();

    bad_instance[2] = (b"INST", vec![0, 0, 0, 0, 0]);
    expect_kind(&build_package(&bad_instance), MtpErrorKind::InvalidInstance);

    let mut model_out = standard_chunks();

    model_out[2] = (b"INST", inst_records(&[(9, &[0])]));
    expect_kind(&build_package(&model_out), MtpErrorKind::InvalidModelIndex);

    let mut material_out = standard_chunks();

    material_out[2] = (b"INST", inst_records(&[(0, &[9])]));
    expect_kind(
        &build_package(&material_out),
        MtpErrorKind::InvalidMaterialIndex,
    );

    let mut texture_out = standard_chunks();

    texture_out[2] = (b"INST", inst_records(&[(0, &[0])]));
    texture_out[3] = (b"TEXF", name_list(&["tex_a"]));
    texture_out[5] = (b"GTT ", gtt_entries(&[(3, -1)]));
    expect_kind(
        &build_package(&texture_out),
        MtpErrorKind::InvalidTextureIndex,
    );

    let mut palette_out = standard_chunks();

    palette_out[5] = (b"GTT ", gtt_entries(&[(0, 4)]));
    expect_kind(
        &build_package(&palette_out),
        MtpErrorKind::InvalidPaletteIndex,
    );

    let mut bad_palf = standard_chunks();

    bad_palf[4] = (b"PALF", vec![0, 0]);
    expect_kind(&build_package(&bad_palf), MtpErrorKind::InvalidPaletteTable);
}
