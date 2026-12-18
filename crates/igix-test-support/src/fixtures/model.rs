//! Synthetic MEF model byte builders shared by world and format tests.

use crate::build_ilff_container;

use super::{put_f32, put16, put32};

/// Wraps reversed inner chunks in an OCEM ILFF model container.
fn mef_container(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let reversed: Vec<[u8; 4]> = chunks
        .iter()
        .map(|(tag, _)| {
            let mut storage = **tag;

            storage.reverse();

            storage
        })
        .collect();
    let mut entries = Vec::with_capacity(chunks.len());

    for (index, (_, payload)) in chunks.iter().enumerate() {
        entries.push((&reversed[index], *payload));
    }

    build_ilff_container(4, b"OCEM", &entries)
}

/// Builds a MESH payload with one geometry format and count set.
fn mesh_block(format: u32, triangles: u32, vertices: u32, payload_size: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 0x9c];

    put_f32(&mut raw, 0, 0.1);
    put32(&mut raw, 0x20, format);
    put32(&mut raw, 0x60, triangles);
    put32(&mut raw, 0x64, vertices);
    put32(&mut raw, 0x68, payload_size);

    raw
}

/// Builds a rigid format-0 RD3D count payload.
fn rigid_counts(triangles: u32, sections: u32, vertices: u32) -> Vec<u8> {
    let mut raw = vec![0_u8; 48];

    for (offset, value) in [(0, 4), (4, triangles), (8, sections), (12, vertices)] {
        put32(&mut raw, offset, value);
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

/// Builds one raw 0x1c-byte REND section with three indices.
fn rend_section(descriptor: (u16, u16, u16, u16)) -> Vec<u8> {
    let (slot, base, count, next) = descriptor;
    let mut raw = vec![0_u8; 0x1c];

    raw[0] = 0xaa;
    put16(&mut raw, 0x0c, 3);
    put16(&mut raw, 0x0e, next);
    put16(&mut raw, 0x10, slot);
    put16(&mut raw, 0x12, base);
    put16(&mut raw, 0x14, count);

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

    let mut rend = rend_section((0, 0, 3, 6));

    rend.extend_from_slice(&rend_section((u16::MAX, 3, 3, u16::MAX)));

    let rd3d = rigid_counts(2, 2, 6);
    let total = (vrtx.len() + rend.len() + rd3d.len()) as u32;
    let mesh = mesh_block(0, 2, 6, total);

    mef_container(&[
        (b"ATTA", &[0_u8; 68]),
        (b"MESH", &mesh),
        (b"RD3D", &rd3d),
        (b"REND", &rend),
        (b"VRTX", &vrtx),
    ])
}

/// Builds one empty format-1 model rejected by the rigid renderer baseline.
#[must_use]
pub fn build_skinned_empty_model() -> Vec<u8> {
    let mut rd3d = vec![0_u8; 56];

    put32(&mut rd3d, 0, 4);

    let mesh = mesh_block(1, 0, 0, 56);

    mef_container(&[
        (b"MESH", &mesh),
        (b"RD3D", &rd3d),
        (b"REND", &[]),
        (b"VRTX", &[]),
    ])
}
