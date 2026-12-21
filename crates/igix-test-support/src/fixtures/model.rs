//! Synthetic MEF model byte builders shared by world and format tests.

use crate::{IlffChunkFixture, build_ilff_container};

use super::{put_f32, put_halfword, put_word};

/// Wraps reversed inner chunks in an OCEM ILFF model container.
fn mef_container(chunks: &[IlffChunkFixture<'_>]) -> Vec<u8> {
    let reversed_tags: Vec<Vec<u8>> = chunks
        .iter()
        .map(|chunk| chunk.tag.iter().rev().copied().collect())
        .collect();
    let entries: Vec<IlffChunkFixture<'_>> = chunks
        .iter()
        .zip(&reversed_tags)
        .map(|(chunk, tag)| IlffChunkFixture::new(tag, chunk.payload))
        .collect();

    build_ilff_container(4, b"OCEM", &entries)
}

/// Wraps one MEF model's MESH, RD3D, REND and VRTX chunks with optional ATTA.
fn model_container(
    mesh: &[u8],
    rd3d: &[u8],
    rend: &[u8],
    vrtx: &[u8],
    attachment: Option<&[u8]>,
) -> Vec<u8> {
    let mut chunks = Vec::new();

    if let Some(payload) = attachment {
        chunks.push(IlffChunkFixture::new(b"ATTA", payload));
    }

    chunks.push(IlffChunkFixture::new(b"MESH", mesh));
    chunks.push(IlffChunkFixture::new(b"RD3D", rd3d));
    chunks.push(IlffChunkFixture::new(b"REND", rend));
    chunks.push(IlffChunkFixture::new(b"VRTX", vrtx));

    mef_container(&chunks)
}

/// Builds a MESH payload with one geometry format and count set.
fn mesh_block(format: u32, triangles: u32, vertices: u32, payload_size: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 0x9c];

    put_f32(&mut raw, 0, 0.1);
    put_word(&mut raw, 0x20, format);
    put_word(&mut raw, 0x60, triangles);
    put_word(&mut raw, 0x64, vertices);
    put_word(&mut raw, 0x68, payload_size);

    raw
}

/// Builds a rigid format-0 RD3D count payload.
fn rigid_counts(triangles: u32, sections: u32, vertices: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 48];

    for (offset, value) in [(0, 4), (4, triangles), (8, sections), (12, vertices)] {
        put_word(&mut raw, offset, value);
    }

    raw
}

/// Builds one format-0 vertex record from eight floats.
fn vertex_record(values: &[f32]) -> Vec<u8> {
    let mut raw = vec![0_u8; 32];

    for (index, value) in values.iter().enumerate() {
        put_f32(&mut raw, index * 4, *value);
    }

    raw
}

/// Descriptor fields for one synthetic REND section with three indices.
struct RenderSectionFixture {
    /// Material texture slot stored at REND offset `0x10`.
    texture_slot: u16,

    /// First vertex index stored at REND offset `0x12`.
    vertex_base: u16,

    /// Number of vertices in the section stored at REND offset `0x14`.
    vertex_count: u16,

    /// Next-section byte count stored at REND offset `0x0e`.
    next_word: u16,
}

/// Builds one raw 0x1c-byte REND section with three indices.
fn rend_section(descriptor: RenderSectionFixture) -> Vec<u8> {
    let mut raw = vec![0_u8; 0x1c];

    raw[0] = 0xaa;
    put_halfword(&mut raw, 0x0c, 3);
    put_halfword(&mut raw, 0x0e, descriptor.next_word);
    put_halfword(&mut raw, 0x10, descriptor.texture_slot);
    put_halfword(&mut raw, 0x12, descriptor.vertex_base);
    put_halfword(&mut raw, 0x14, descriptor.vertex_count);

    for index in [0_u16, 1, 2] {
        raw.extend_from_slice(&index.to_le_bytes());
    }

    raw
}

/// Builds one rigid format-0 model with six vertices and two sections.
#[must_use]
pub fn build_rigid_model() -> Vec<u8> {
    let mut vrtx = Vec::new();
    let rows: [[f32; 8]; 6] = [
        [4096.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        [4096.0, 4096.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0],
        [0.0, 4096.0, 0.0, 1.0, 0.0, 0.0, 0.5, 0.5],
        [0.0, 0.0, 4096.0, 1.0, 0.0, 0.0, 0.25, 0.75],
        [4096.0, 4096.0, 4096.0, 1.0, 0.0, 0.0, 1.0, 1.0],
    ];

    for row in rows {
        vrtx.extend_from_slice(&vertex_record(&row));
    }

    let mut rend = rend_section(RenderSectionFixture {
        texture_slot: 0,
        vertex_base: 0,
        vertex_count: 3,
        next_word: 6,
    });

    rend.extend_from_slice(&rend_section(RenderSectionFixture {
        texture_slot: u16::MAX,
        vertex_base: 3,
        vertex_count: 3,
        next_word: u16::MAX,
    }));

    let rd3d = rigid_counts(2, 2, 6);
    let total = (vrtx.len() + rend.len() + rd3d.len()) as u32;
    let mesh = mesh_block(0, 2, 6, total);

    model_container(&mesh, &rd3d, &rend, &vrtx, Some(&[0_u8; 68]))
}

/// Builds one empty format-1 model payload.
#[must_use]
pub fn build_skinned_empty_model() -> Vec<u8> {
    let mut rd3d = vec![0_u8; 56];

    put_word(&mut rd3d, 0, 4);

    let mesh = mesh_block(1, 0, 0, 56);

    model_container(&mesh, &rd3d, &[], &[], None)
}

/// Three-component raw position or normal in a synthetic MEF vertex.
#[derive(Debug, Clone, Copy)]
struct FixturePoint {
    /// Raw X component in model units.
    x: f32,

    /// Raw Y component in model units.
    y: f32,

    /// Raw Z component in model units.
    z: f32,
}

impl FixturePoint {
    /// Creates one raw point from scalar X, Y and Z components.
    const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// Builds the three format-1 skinned vertex records used by synthetic tests.
fn skinned_vertex_buffer() -> Vec<u8> {
    let mut vrtx = Vec::new();
    let origin = FixturePoint::new(4096.0, 0.0, 0.0);
    let up = FixturePoint::new(0.0, 0.0, 1.0);

    vrtx.extend_from_slice(&skinned_vertex_record(origin, up, 1.0, 0, 0));
    vrtx.extend_from_slice(&skinned_vertex_record(
        origin,
        FixturePoint::new(1.0, 0.0, 0.0),
        1.0,
        0,
        1,
    ));
    vrtx.extend_from_slice(&skinned_vertex_record(origin, up, 0.5, 0, 1));

    vrtx
}

/// Builds one format-1 skinned model with two base vertices and one extra influence.
#[must_use]
pub fn build_skinned_model() -> Vec<u8> {
    let vrtx = skinned_vertex_buffer();
    let mut rend = vec![0_u8; 0x1c];

    put_halfword(&mut rend, 0x0c, 3);
    put_halfword(&mut rend, 0x0e, u16::MAX);
    put_halfword(&mut rend, 0x10, u16::MAX);
    put_halfword(&mut rend, 0x12, 0);
    put_halfword(&mut rend, 0x14, 2);

    for index in [0_u16, 1, 0] {
        rend.extend_from_slice(&index.to_le_bytes());
    }

    let mut rd3d = vec![0_u8; 56];

    for (offset, value) in [(0, 4), (4, 1), (8, 1), (12, 1), (16, 2), (20, 3)] {
        put_word(&mut rd3d, offset, value);
    }

    let total = (vrtx.len() + rend.len() + rd3d.len()) as u32;
    let mesh = mesh_block(1, 1, 3, total);

    model_container(&mesh, &rd3d, &rend, &vrtx, None)
}

/// Builds one 40-byte format-1 vertex record with trailing skin fields.
fn skinned_vertex_record(
    position: FixturePoint,
    normal: FixturePoint,
    weight: f32,
    output_index: u16,
    bone_index: u16,
) -> Vec<u8> {
    let mut record = vec![0_u8; 40];

    put_f32(&mut record, 0, position.x);
    put_f32(&mut record, 4, position.y);
    put_f32(&mut record, 8, position.z);
    put_f32(&mut record, 12, normal.x);
    put_f32(&mut record, 16, normal.y);
    put_f32(&mut record, 20, normal.z);
    put_f32(&mut record, 32, weight);
    put_halfword(&mut record, 36, output_index);
    put_halfword(&mut record, 38, bone_index);

    record
}
