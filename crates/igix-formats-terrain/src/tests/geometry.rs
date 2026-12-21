//! Packed terrain geometry synthetic fixtures and validation tests.

use crate::{TerrainErrorKind, TerrainGeometry};

fn pack_vertex(x: i8, y: i8, z: i8, reference: u8, selector_a: u8, selector_b: u8) -> u32 {
    let x = (i16::from(x) + 24) as u32;
    let y = (i16::from(y) + 24) as u32;
    let z = (i16::from(z) + 24) as u32;

    (x << 26)
        | (y << 20)
        | (z << 14)
        | (u32::from(selector_b) << 8)
        | (u32::from(selector_a) << 6)
        | u32::from(reference)
}

fn build_block(triangles: &[u32], group_a: i16, group_b: i16, vertices: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.extend_from_slice(&(triangles.len() as i16).to_le_bytes());
    bytes.extend_from_slice(&((triangles.len() * 4) as i16).to_le_bytes());
    bytes.extend_from_slice(&group_a.to_le_bytes());
    bytes.extend_from_slice(&group_b.to_le_bytes());

    for triangle in triangles {
        bytes.extend_from_slice(&triangle.to_le_bytes());
    }

    for vertex in vertices {
        bytes.extend_from_slice(&vertex.to_le_bytes());
    }

    bytes
}

fn expect_kind(bytes: &[u8], expected: TerrainErrorKind) {
    match TerrainGeometry::parse(bytes) {
        Ok(_) => panic!("expected geometry error {expected:?}"),
        Err(error) => assert_eq!(error.kind(), expected),
    }
}

#[test]
fn geometry_decodes_blocks_triangles_packed_vertices_and_references() {
    let triangle = u32::from_le_bytes([0, 1, 2, 0xe0]);
    let vertices = [
        pack_vertex(-24, -24, -24, 0, 1, 2),
        pack_vertex(0, 1, 2, 0, 3, 0),
        pack_vertex(39, -1, 5, 1, 2, 1),
    ];
    let mut bytes = build_block(&[triangle], 2, 1, &vertices);
    let second_offset = bytes.len();

    bytes.extend_from_slice(&build_block(&[], 0, 0, &[]));

    let geometry = TerrainGeometry::parse(&bytes).expect("valid geometry");

    assert_eq!(geometry.blocks().len(), 2);
    assert_eq!(geometry.bytes(), bytes.as_slice());
    assert!(geometry.block_at(0).is_some());
    assert!(geometry.block_at(second_offset).is_some());
    assert!(geometry.block_at(1).is_none());

    let block = &geometry.blocks()[0];

    assert_eq!(block.offset(), 0);
    assert_eq!(block.group_a_count(), 2);
    assert_eq!(block.group_b_count(), 1);
    assert_eq!(block.raw().len(), bytes.len() - 8);
    assert_eq!(block.triangles().len(), 1);

    let indices = block.triangles()[0].indices();

    assert_eq!(indices.first, 0);
    assert_eq!(indices.second, 1);
    assert_eq!(indices.third, 2);
    assert_eq!(block.triangles()[0].high_byte(), 0xe0);
    assert_eq!(block.triangles()[0].raw_word(), triangle);
    assert_eq!(block.vertices().len(), 3);
    assert_eq!(block.vertices()[0].x, -24);
    assert_eq!(block.vertices()[1].y, 1);
    assert_eq!(block.vertices()[1].z, 2);
    assert_eq!(block.vertices()[1].uv_selector_a, 3);
    assert_eq!(block.vertices()[0].uv_selector_b, 2);
    assert_eq!(block.vertices()[0].reference, None);
    assert_eq!(block.vertices()[2].x, 39);
    assert_eq!(block.group_b_vertices()[0].reference, Some(1));
}

/// Builds one valid geometry block with three vertices and one triangle.
fn valid_geometry_block() -> Vec<u8> {
    build_block(
        &[u32::from_le_bytes([0, 1, 2, 0xe0])],
        3,
        0,
        &[
            pack_vertex(0, 0, 0, 0, 0, 0),
            pack_vertex(1, 1, 1, 0, 0, 0),
            pack_vertex(2, 2, 2, 0, 0, 0),
        ],
    )
}

#[test]
fn geometry_rejects_malformed_headers_bounds_and_indices() {
    expect_kind(&[0; 3], TerrainErrorKind::InvalidGeometryHeader);

    let valid = valid_geometry_block();

    let mut negative_count = valid.clone();

    negative_count[0..2].copy_from_slice(&(-1_i16).to_le_bytes());
    expect_kind(&negative_count, TerrainErrorKind::InvalidGeometryHeader);

    let mut bad_offset = valid.clone();

    bad_offset[2..4].copy_from_slice(&0_i16.to_le_bytes());
    expect_kind(&bad_offset, TerrainErrorKind::InvalidGeometryHeader);

    let mut overrun = valid.clone();

    overrun.pop();
    expect_kind(&overrun, TerrainErrorKind::InvalidGeometryBounds);

    let mut trailing = valid;

    trailing.extend_from_slice(&[0; 4]);
    expect_kind(&trailing, TerrainErrorKind::InvalidGeometryHeader);

    let bad_index = build_block(
        &[u32::from_le_bytes([0, 1, 2, 0xe0])],
        1,
        0,
        &[pack_vertex(0, 0, 0, 0, 0, 0)],
    );

    expect_kind(&bad_index, TerrainErrorKind::InvalidTriangleIndex);

    let bad_reference = build_block(
        &[],
        1,
        1,
        &[pack_vertex(0, 0, 0, 0, 0, 0), pack_vertex(0, 0, 0, 3, 0, 0)],
    );

    expect_kind(&bad_reference, TerrainErrorKind::InvalidVertexReference);
}
