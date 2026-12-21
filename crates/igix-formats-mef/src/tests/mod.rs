//! Synthetic unit tests for MEF inner-ILFF geometry parsing.

use igix_test_support::{IlffChunkFixture, build_ilff_container, write_u16_le, write_u32_le};

mod collision;

use super::{
    MefChunkKind, MefErrorKind, MefFormat, MefModel, TextureUv, VertexExtra, VertexPosition,
};

const MESH_SIZE: usize = 0x9c;

fn reverse_tag(tag: &[u8; 4]) -> [u8; 4] {
    [tag[3], tag[2], tag[1], tag[0]]
}

fn build_mef(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let tags: Vec<[u8; 4]> = chunks.iter().map(|(tag, _)| reverse_tag(tag)).collect();
    let stored: Vec<IlffChunkFixture<'_>> = tags
        .iter()
        .zip(chunks.iter())
        .map(|(tag, (_, payload))| IlffChunkFixture::new(tag, payload))
        .collect();

    build_ilff_container(4, b"OCEM", &stored)
}

pub(super) fn write_f32_le(bytes: &mut [u8], offset: usize, value: f32) {
    write_u32_le(bytes, offset, value.to_bits());
}

pub(super) fn mesh_payload(
    format: u32,
    triangle_count: u32,
    vertex_count: u32,
    geometry_size: u32,
) -> Vec<u8> {
    let mut bytes = vec![0_u8; MESH_SIZE];

    write_f32_le(&mut bytes, 0, 0.1);
    write_u32_le(&mut bytes, 0x20, format);
    write_u32_le(&mut bytes, 0x60, triangle_count);
    write_u32_le(&mut bytes, 0x64, vertex_count);
    write_u32_le(&mut bytes, 0x68, geometry_size);
    bytes[0x30..0x34].copy_from_slice(&[9, 8, 7, 6]);

    bytes
}

pub(super) fn rd3d_payload(
    format: u32,
    triangle_count: u32,
    sections: u32,
    vertices: u32,
) -> Vec<u8> {
    let mut bytes = vec![0_u8; if format == 0 { 48 } else { 56 }];

    write_u32_le(&mut bytes, 0, 4);

    match format {
        0 => {
            write_u32_le(&mut bytes, 4, triangle_count);
            write_u32_le(&mut bytes, 8, sections);
            write_u32_le(&mut bytes, 12, vertices);
        }
        1 => {
            write_u32_le(&mut bytes, 4, triangle_count);
            write_u32_le(&mut bytes, 8, sections);
            write_u32_le(&mut bytes, 12, 1);
            write_u32_le(&mut bytes, 16, vertices - 1);
            write_u32_le(&mut bytes, 20, vertices);
        }
        _ => {
            write_u32_le(&mut bytes, 4, u32::from(triangle_count != 0));
            write_u32_le(&mut bytes, 8, triangle_count);
            write_u32_le(&mut bytes, 12, sections);
            write_u32_le(&mut bytes, 16, vertices);
        }
    }

    bytes
}

fn vertex_record(format: u32, offset: f32) -> Vec<u8> {
    let mut bytes = vec![0_u8; if format == 0 { 32 } else { 40 }];

    for (index, value) in [offset, offset + 1.0, offset + 2.0].iter().enumerate() {
        write_f32_le(&mut bytes, index * 4, *value);
    }

    for (index, value) in [0.0_f32, 1.0, 0.0].iter().enumerate() {
        write_f32_le(&mut bytes, 12 + index * 4, *value);
    }

    write_f32_le(&mut bytes, 24, offset / 10.0);
    write_f32_le(&mut bytes, 28, offset / 20.0);

    if format == 3 {
        write_f32_le(&mut bytes, 32, 0.25);
        write_f32_le(&mut bytes, 36, 0.75);
    } else if format == 1 {
        write_f32_le(&mut bytes, 32, 0.5);
        write_u16_le(&mut bytes, 36, 0);
        write_u16_le(&mut bytes, 38, 3);
    }

    bytes
}

fn vertex_buffer(format: u32, count: usize) -> Vec<u8> {
    let mut bytes = Vec::new();

    for index in 0..count {
        bytes.extend_from_slice(&vertex_record(format, index as f32 * 10.0));
    }

    bytes
}

fn section_record(
    format: u32,
    indices: &[u16],
    next: u16,
    texture_slot: u16,
    vertex_base: u16,
    vertex_count: u16,
) -> Vec<u8> {
    let mut bytes = vec![0_u8; if format == 3 { 0x20 } else { 0x1c }];

    bytes[0] = 0xaa;
    write_u16_le(&mut bytes, 0x0c, indices.len() as u16);
    write_u16_le(&mut bytes, 0x0e, next);
    write_u16_le(&mut bytes, 0x10, texture_slot);

    if format == 3 {
        write_u16_le(&mut bytes, 0x14, vertex_base);
        write_u16_le(&mut bytes, 0x16, vertex_count);
    } else {
        write_u16_le(&mut bytes, 0x12, vertex_base);
        write_u16_le(&mut bytes, 0x14, vertex_count);
    }

    for index in indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }

    bytes
}

fn attachment_payload() -> Vec<u8> {
    let mut bytes = vec![0_u8; 68];

    bytes[..7].copy_from_slice(b"child_1");
    write_f32_le(&mut bytes, 16, 1.5);
    write_f32_le(&mut bytes, 20, -2.25);
    write_f32_le(&mut bytes, 24, 3.0);
    write_f32_le(&mut bytes, 28, 1.0);
    write_f32_le(&mut bytes, 32, -1.0);
    write_f32_le(&mut bytes, 36, 0.0);
    write_f32_le(&mut bytes, 40, 1.0);
    write_f32_le(&mut bytes, 44, 0.0);
    write_f32_le(&mut bytes, 48, 0.0);
    write_f32_le(&mut bytes, 52, 0.0);
    write_f32_le(&mut bytes, 56, 0.0);
    write_f32_le(&mut bytes, 60, 1.0);
    write_u32_le(&mut bytes, 64, 2);

    bytes
}

fn standard_chunks(
    format: u32,
    vertices: usize,
    sections: Vec<Vec<u8>>,
) -> Vec<(&'static [u8; 4], Vec<u8>)> {
    let vrtx = vertex_buffer(format, vertices);
    let sections_count = sections.len() as u32;
    let mut total_indices = 0_usize;

    for section in &sections {
        total_indices += usize::from(u16::from_le_bytes([section[0x0c], section[0x0d]]));
    }

    let triangle_count = (total_indices / 3) as u32;
    let rend: Vec<u8> = sections.into_iter().flatten().collect();
    let rd3d = rd3d_payload(format, triangle_count, sections_count, vertices as u32);
    let geometry_size = (vrtx.len() + rend.len() + rd3d.len()) as u32;
    let mesh = mesh_payload(format, triangle_count, vertices as u32, geometry_size);

    vec![
        (b"ATTA", attachment_payload()),
        (b"MESH", mesh),
        (b"RD3D", rd3d),
        (b"REND", rend),
        (b"VRTX", vrtx),
        (b"ZZZZ", vec![4, 5]),
    ]
}

fn format_three_model(first: Vec<u8>, second: Vec<u8>) -> Vec<u8> {
    let chunks = standard_chunks(3, 3, vec![first, second]);

    build_model(&chunks)
}

pub(super) fn build_model(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let payloads: Vec<(&[u8; 4], &[u8])> = chunks
        .iter()
        .map(|(tag, payload)| (*tag, payload.as_slice()))
        .collect();

    build_mef(&payloads)
}

fn standard_model(format: u32) -> Vec<u8> {
    let section = section_record(format, &[0, 1, 2], u16::MAX, 0, 0, 3);
    let chunks = standard_chunks(format, 3, vec![section]);

    build_model(&chunks)
}

pub(super) fn expect_kind(bytes: &[u8], expected: MefErrorKind) {
    match MefModel::parse(bytes) {
        Ok(_) => panic!("expected MEF error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn format_zero_decodes_vertices_section_indices_and_raw_fields() {
    let bytes = standard_model(0);
    let model = MefModel::parse(&bytes).expect("format 0 model");

    assert!(model.stored_form_bytes().matches(b"OCEM"));
    assert!(model.logical_form_bytes().matches(b"MECO"));
    assert_eq!(model.mesh().version(), 0.1);
    assert_eq!(model.mesh().format(), MefFormat::FormatCompact);
    assert_eq!(model.mesh().triangle_count(), 1);
    assert_eq!(model.geometry_counts().base_vertex_count(), 3);
    assert_eq!(model.vertices().len(), 3);
    assert_eq!(
        model.vertices()[1].position,
        VertexPosition {
            x: 10.0,
            y: 11.0,
            z: 12.0,
        }
    );
    assert_eq!(
        model.vertices()[1].normal,
        VertexPosition {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        }
    );
    assert_eq!(model.vertices()[1].uv, TextureUv { u: 1.0, v: 0.5 });
    assert_eq!(model.vertices()[1].extra, VertexExtra::None);
    assert_eq!(model.sections().len(), 1);
    assert_eq!(model.sections()[0].texture_slot(), Some(0));
    assert_eq!(model.sections()[0].lightmap_page(), None);
    assert_eq!(model.sections()[0].indices(), &[0, 1, 2]);
    assert_eq!(model.sections()[0].raw_header()[0], 0xaa);
    assert_eq!(model.mesh().raw()[0x30..0x34], [9, 8, 7, 6]);
    assert_eq!(model.chunks().len(), 6);
    assert_eq!(model.attachments().len(), 1);

    let mesh_chunk = model.chunk(MefChunkKind::Mesh).expect("mesh");

    assert!(mesh_chunk.stored_tag().matches(b"HSEM"));
    assert!(mesh_chunk.logical_tag().matches(b"MESH"));
    assert_eq!(
        model.chunk(MefChunkKind::Other).expect("other").payload(),
        &[4, 5]
    );
    assert_eq!(model.bytes(), bytes.as_slice());
}

#[test]
fn attachments_decode_name_position_rows_and_bone_index() {
    let bytes = standard_model(0);
    let model = MefModel::parse(&bytes).expect("format 0 model");
    let attachment = &model.attachments()[0];

    assert_eq!(attachment.name, "child_1");
    assert_eq!(
        attachment.position,
        VertexPosition {
            x: 1.5,
            y: -2.25,
            z: 3.0,
        }
    );
    assert_eq!(attachment.rotation.first.x, 1.0);
    assert_eq!(attachment.rotation.first.y, -1.0);
    assert_eq!(attachment.rotation.first.z, 0.0);
    assert_eq!(attachment.rotation.second.x, 1.0);
    assert_eq!(attachment.rotation.second.y, 0.0);
    assert_eq!(attachment.rotation.second.z, 0.0);
    assert_eq!(attachment.rotation.third.x, 0.0);
    assert_eq!(attachment.rotation.third.y, 0.0);
    assert_eq!(attachment.rotation.third.z, 1.0);
    assert_eq!(attachment.bone_index, 2);
}

#[test]
fn format_three_keeps_secondary_uv_and_rebased_section_span() {
    let first = section_record(3, &[0, 1, 0], 6, 0xffff, 0, 2);
    let second = section_record(3, &[0, 0, 0], u16::MAX, 4, 2, 1);
    let bytes = format_three_model(first, second);
    let model = MefModel::parse(&bytes).expect("format 3 model");

    assert_eq!(model.mesh().format(), MefFormat::FormatExtended);
    assert_eq!(
        model.vertices()[0].extra,
        VertexExtra::SecondaryUv { u: 0.25, v: 0.75 }
    );
    assert_eq!(model.sections().len(), 2);
    assert_eq!(model.sections()[0].texture_slot(), None);
    assert_eq!(model.sections()[0].lightmap_page(), Some(0));
    assert_eq!(model.sections()[1].texture_slot(), Some(4));
    assert_eq!(model.sections()[1].lightmap_page(), Some(0));
    assert_eq!(model.sections()[1].vertex_base(), 2);
    assert_eq!(model.sections()[1].indices(), &[2, 2, 2]);
}

#[test]
fn format_three_decodes_lightmap_page_selector_and_sentinel() {
    let mut first = section_record(3, &[0, 1, 0], 6, 0, 0, 2);
    let mut second = section_record(3, &[0, 0, 0], u16::MAX, 4, 2, 1);
    write_u16_le(&mut first, 0x12, 1);
    write_u16_le(&mut second, 0x12, u16::MAX);

    let bytes = format_three_model(first, second);
    let model = MefModel::parse(&bytes).expect("format 3 model");

    assert_eq!(model.sections()[0].lightmap_page(), Some(1));
    assert_eq!(model.sections()[1].lightmap_page(), None);
}

#[test]
fn format_one_decodes_skin_fields_and_base_vertex_spans() {
    let section = section_record(1, &[0, 1, 2], u16::MAX, 1, 0, 3);
    let chunks = standard_chunks(1, 4, vec![section]);
    let bytes = build_model(&chunks);
    let model = MefModel::parse(&bytes).expect("format 1 model");

    assert_eq!(model.geometry_counts().base_vertex_count(), 3);
    assert_eq!(model.geometry_counts().attachment_vertex_count(), 1);
    assert_eq!(model.geometry_counts().total_vertex_count(), 4);
    assert_eq!(
        model.vertices()[0].extra,
        VertexExtra::Skin {
            weight: 0.5,
            output_index: 0,
            bone_index: 3,
        }
    );
    assert_eq!(model.sections()[0].indices(), &[0, 1, 2]);
}

pub(super) fn empty_model_chunks() -> Vec<(&'static [u8; 4], Vec<u8>)> {
    let rd3d = rd3d_payload(3, 0, 0, 0);
    let mesh = mesh_payload(3, 0, 0, rd3d.len() as u32);

    vec![
        (b"MESH", mesh),
        (b"RD3D", rd3d),
        (b"REND", Vec::new()),
        (b"VRTX", Vec::new()),
    ]
}

fn empty_format_three_with_attachment(attachment: Option<&[u8]>) -> Vec<u8> {
    let mut chunks = Vec::new();

    if let Some(payload) = attachment {
        chunks.push((b"ATTA", payload.to_vec()));
    }

    chunks.extend(empty_model_chunks());

    build_model(&chunks)
}

#[test]
fn empty_models_are_accepted_with_zero_counts() {
    let bytes = empty_format_three_with_attachment(None);
    let model = MefModel::parse(&bytes).expect("empty format 3 model");

    assert_eq!(model.vertices().len(), 0);
    assert_eq!(model.sections().len(), 0);
    assert_eq!(model.mesh().triangle_count(), 0);
}

#[test]
fn container_and_required_chunk_failures_are_structured() {
    assert_eq!(
        MefModel::parse(b"ILF").expect_err("short").kind(),
        MefErrorKind::Container
    );

    let missing_bytes = build_mef(&[(b"MESH", &mesh_payload(0, 0, 0, 0))]);
    expect_kind(&missing_bytes, MefErrorKind::MissingChunk);

    let rd3d = rd3d_payload(0, 0, 0, 0);
    let mesh = mesh_payload(0, 0, 0, rd3d.len() as u32);
    let duplicate_bytes = build_mef(&[
        (b"MESH", &mesh),
        (b"MESH", &mesh),
        (b"RD3D", &rd3d),
        (b"REND", &[]),
        (b"VRTX", &[]),
    ]);
    expect_kind(&duplicate_bytes, MefErrorKind::DuplicateChunk);
}

#[test]
fn malformed_attachment_payload_is_rejected() {
    let bytes = empty_format_three_with_attachment(Some(&[1, 2, 3]));

    expect_kind(&bytes, MefErrorKind::InvalidAttachment);
}

#[test]
fn mesh_rd3d_vrtx_and_rend_validation_reject_malformed_models() {
    let valid = standard_model(0);

    let mut bad_version = valid.clone();
    let mesh_payload_offset = start_of_chunk(&bad_version, b"HSEM") + 16;

    write_u32_le(&mut bad_version, mesh_payload_offset, 0);

    expect_kind(&bad_version, MefErrorKind::InvalidMeshHeader);

    let mut bad_format = valid.clone();
    let format_offset = start_of_chunk(&bad_format, b"HSEM") + 16 + 0x20;

    write_u32_le(&mut bad_format, format_offset, 7);
    expect_kind(&bad_format, MefErrorKind::UnsupportedFormat);

    let mut bad_counts = valid.clone();
    let mesh_count_offset = start_of_chunk(&bad_counts, b"HSEM") + 16 + 0x60;

    write_u32_le(&mut bad_counts, mesh_count_offset, 9);
    expect_kind(&bad_counts, MefErrorKind::InvalidCounts);

    let mut bad_geometry_size = valid;
    let geometry_size_offset = start_of_chunk(&bad_geometry_size, b"HSEM") + 16 + 0x68;

    write_u32_le(&mut bad_geometry_size, geometry_size_offset, 1);
    expect_kind(&bad_geometry_size, MefErrorKind::InvalidGeometrySize);
}

fn start_of_chunk(bytes: &[u8], stored_tag: &[u8; 4]) -> usize {
    let root_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let mut position = 20;

    while position < root_size {
        if &bytes[position..position + 4] == stored_tag {
            return position;
        }

        let offset = u32::from_le_bytes([
            bytes[position + 12],
            bytes[position + 13],
            bytes[position + 14],
            bytes[position + 15],
        ]) as usize;

        if offset == 0 {
            break;
        }

        position += offset;
    }

    panic!("chunk not found");
}
