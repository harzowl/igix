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

    assert_eq!(part.layer, crate::MefCollisionLayer::DefaultWorld);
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

/// Builds one two-level `CMSH` header payload with the supplied counts.
fn collision_levels_payload(
    default_faces: u32,
    default_vertices: u32,
    player_faces: u32,
    player_vertices: u32,
) -> Vec<u8> {
    let mut bytes = vec![0_u8; 64];

    bytes[0..4].copy_from_slice(&default_faces.to_le_bytes());
    bytes[4..8].copy_from_slice(&default_vertices.to_le_bytes());
    bytes[32..36].copy_from_slice(&player_faces.to_le_bytes());
    bytes[36..40].copy_from_slice(&player_vertices.to_le_bytes());

    bytes
}

fn collision_level_model(default_present: bool, player_present: bool) -> Vec<u8> {
    let vertices =
        collision_vertex_payload(&[(0.0, 0.0, 0.0), (4096.0, 0.0, 0.0), (0.0, 0.0, 4096.0)]);
    let triangles = collision_triangle_payload(&[(0, 1, 2, 0)]);
    let materials = collision_material_payload(0xffff, 7);
    let empty_vertices = Vec::new();
    let empty_triangles = Vec::new();
    let empty_materials = Vec::new();
    let default = if default_present {
        (&vertices, &triangles, &materials)
    } else {
        (&empty_vertices, &empty_triangles, &empty_materials)
    };
    let player = if player_present {
        (&vertices, &triangles, &materials)
    } else {
        (&empty_vertices, &empty_triangles, &empty_materials)
    };

    collision_fixture_model(&[
        (b"CVTX", default.0.clone()),
        (b"CFCE", default.1.clone()),
        (b"CMAT", default.2.clone()),
        (b"CVTX", player.0.clone()),
        (b"CFCE", player.1.clone()),
        (b"CMAT", player.2.clone()),
        (
            b"CMSH",
            collision_levels_payload(
                u32::from(default_present),
                u32::from(default_present) * 3,
                u32::from(player_present),
                u32::from(player_present) * 3,
            ),
        ),
    ])
}

#[test]
fn collision_hsmc_headers_label_default_world_and_player_levels() {
    let bytes = collision_level_model(true, true);
    let model = MefModel::parse(&bytes).expect("two-level collision model");

    assert_eq!(model.collision_parts().len(), 2);
    assert_eq!(
        model.collision_parts()[0].layer,
        crate::MefCollisionLayer::DefaultWorld
    );
    assert_eq!(
        model.collision_parts()[1].layer,
        crate::MefCollisionLayer::Player
    );
}

#[test]
fn collision_hsmc_headers_preserve_player_level_when_default_is_empty() {
    let bytes = collision_level_model(false, true);
    let model = MefModel::parse(&bytes).expect("player-only collision model");

    assert_eq!(model.collision_parts().len(), 1);
    assert_eq!(
        model.collision_parts()[0].layer,
        crate::MefCollisionLayer::Player
    );
}

#[test]
fn truncated_collision_hsmc_header_fails_closed() {
    let mut chunks = empty_model_chunks();

    chunks.push((b"CMSH", vec![0_u8; 16]));

    let bytes = build_model(&chunks);

    expect_kind(&bytes, MefErrorKind::InvalidCollision);
}
