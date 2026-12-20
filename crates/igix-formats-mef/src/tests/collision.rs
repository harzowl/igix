//! Synthetic tests for optional MEF collision mesh chunks.

use igix_test_support::write_u16_le;

use super::{MefErrorKind, MefModel, build_model, empty_model_chunks, expect_kind, write_f32_le};

fn collision_fixture_model(collision: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut chunks = empty_model_chunks();

    chunks.extend(
        collision
            .iter()
            .map(|(tag, payload)| (*tag, payload.clone())),
    );

    build_model(&chunks)
}

fn collision_vertex_payload(vertices: &[(f32, f32, f32)]) -> Vec<u8> {
    let mut bytes = Vec::new();

    for (x, y, z) in vertices {
        for value in [*x, *y, *z, 0.0] {
            let start = bytes.len();

            bytes.resize(start + 4, 0);
            write_f32_le(&mut bytes, start, value);
        }
    }

    bytes
}

fn collision_triangle_payload(triangles: &[(u16, u16, u16, u16)]) -> Vec<u8> {
    let mut bytes = Vec::new();

    for (first, second, third, material) in triangles {
        for value in [*first, *second, *third, *material] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }

    bytes
}

fn collision_material_payload(portal: u16, material_id: i16) -> Vec<u8> {
    let mut bytes = vec![0_u8; 12];

    write_f32_le(&mut bytes, 0, 0.5);
    write_u16_le(&mut bytes, 4, portal);
    write_u16_le(&mut bytes, 6, 2);
    write_u16_le(&mut bytes, 8, material_id as u16);

    bytes
}

fn collision_parts_model() -> Vec<u8> {
    let vertices =
        collision_vertex_payload(&[(0.0, 0.0, 0.0), (4096.0, 0.0, 0.0), (0.0, 0.0, 4096.0)]);
    let triangles = collision_triangle_payload(&[(0, 1, 2, 0)]);
    let materials = collision_material_payload(0xffff, 7);

    collision_fixture_model(&[
        (b"CVTX", vertices.clone()),
        (b"CFCE", triangles.clone()),
        (b"CMAT", materials.clone()),
        (b"CVTX", Vec::new()),
        (b"CFCE", Vec::new()),
        (b"CMAT", Vec::new()),
    ])
}

#[test]
fn collision_chunks_decode_vertices_triangles_and_materials() {
    let bytes = collision_parts_model();
    let model = MefModel::parse(&bytes).expect("collision model");

    assert_eq!(model.collision_parts().len(), 1);

    let part = &model.collision_parts()[0];

    assert_eq!(part.vertices.len(), 3);
    assert_eq!(part.vertices[1].x, 4096.0);
    assert_eq!(part.triangles.len(), 1);
    assert_eq!(part.triangles[0].first, 0);
    assert_eq!(part.triangles[0].third, 2);
    assert_eq!(part.triangles[0].material, 0);
    assert_eq!(part.materials.len(), 1);
    assert_eq!(part.materials[0].opacity, 0.5);
    assert_eq!(part.materials[0].portal, 0xffff);
    assert_eq!(part.materials[0].material_id, 7);
}

#[test]
fn malformed_collision_chunks_fail_closed() {
    let bad_vertices = collision_fixture_model(&[(b"CVTX", vec![0; 15])]);

    expect_kind(&bad_vertices, MefErrorKind::InvalidCollision);

    let vertices = collision_vertex_payload(&[(0.0, 0.0, 0.0)]);
    let triangles = collision_triangle_payload(&[(0, 1, 0, 0)]);
    let materials = collision_material_payload(0xffff, 1);
    let bad_index = collision_fixture_model(&[
        (b"CVTX", vertices.clone()),
        (b"CFCE", triangles),
        (b"CMAT", materials.clone()),
    ]);

    expect_kind(&bad_index, MefErrorKind::InvalidCollision);

    let bad_material = collision_fixture_model(&[
        (b"CVTX", vertices),
        (b"CFCE", collision_triangle_payload(&[(0, 0, 0, 1)])),
        (b"CMAT", materials),
    ]);

    expect_kind(&bad_material, MefErrorKind::InvalidCollision);
}
