use igix_core::RawPosition;
use igix_formats_terrain::TerrainVertex;

use super::decode::morph_weight;
use super::groups::{TerrainLayer, mask_mode_for, uv_axis_mode};
use super::orient_triangle;
use super::references::resolve_references;
use crate::terrain::source::{GeometryBlockData, GeometryTriangle};

/// Retail default scene grid size used to evaluate morph weights.
const GRID: i32 = 163;

/// Packed group-B corner targets from one reflected cell geometry block.
const GROUP_B_REFERENCES: [Option<u8>; 9] = [
    Some(0),
    Some(0),
    Some(1),
    Some(3),
    Some(2),
    Some(2),
    Some(0),
    Some(0),
    Some(2),
];

/// Evaluates one encoded mask formula mode at the supplied live morph weight.
fn evaluate_mode(mode: u8, weight: f32) -> f32 {
    let complement = 1.0 - weight;

    match mode {
        1 => complement,
        2 => complement * complement,
        3 => weight,
        4 => weight * weight,
        5 => weight * complement,
        _ => 0.0,
    }
}

#[test]
fn vertex_masks_crossfade_projections_and_parent_material() {
    let base = TerrainLayer::Base;
    let secondary = TerrainLayer::Secondary;

    assert_eq!(mask_mode_for(base, 3, 3, None), 1);
    assert_eq!(mask_mode_for(secondary, 3, 3, None), 3);
    assert_eq!(mask_mode_for(base, 2, 3, Some(2)), 5);
    assert_eq!(mask_mode_for(secondary, 2, 3, Some(2)), 4);
    assert_eq!(mask_mode_for(base, 3, 3, Some(2)), 2);
    assert_eq!(mask_mode_for(secondary, 3, 3, Some(2)), 5);
    assert_eq!(mask_mode_for(base, 4, 3, Some(2)), 0);
    assert_eq!(mask_mode_for(secondary, 4, 3, Some(2)), 0);

    assert_eq!(evaluate_mode(1, 0.0), 1.0);
    assert_eq!(evaluate_mode(1, 1.0), 0.0);
    assert_eq!(evaluate_mode(3, 0.0), 0.0);
    assert_eq!(evaluate_mode(3, 1.0), 1.0);
    assert!((evaluate_mode(5, 0.5) - 0.25).abs() < 1.0e-6);
    assert!((evaluate_mode(2, 0.5) - 0.25).abs() < 1.0e-6);
    assert!((evaluate_mode(4, 0.5) - 0.25).abs() < 1.0e-6);
}

#[test]
fn morph_weight_grows_with_camera_distance_and_clamps() {
    let camera = RawPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let near = RawPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let middle = RawPosition {
        x: 270_000.0,
        y: 0.0,
        z: 0.0,
    };
    let far = RawPosition {
        x: 10_000_000.0,
        y: 0.0,
        z: 0.0,
    };

    assert_eq!(morph_weight(near, 15, camera, GRID), 0.0);

    let middle_weight = morph_weight(middle, 15, camera, GRID);

    assert!(middle_weight > 0.0 && middle_weight < 1.0);
    assert_eq!(morph_weight(far, 15, camera, GRID), 1.0);
}

#[test]
fn morph_weight_moves_with_camera_and_level_scale() {
    let vertex = RawPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let near_camera = RawPosition {
        x: 200_000.0,
        y: 0.0,
        z: 0.0,
    };
    let far_camera = RawPosition {
        x: 400_000.0,
        y: 0.0,
        z: 0.0,
    };

    let near_weight = morph_weight(vertex, 15, near_camera, GRID);
    let far_weight = morph_weight(vertex, 15, far_camera, GRID);

    assert_eq!(near_weight, 0.0);
    assert_eq!(far_weight, 1.0);
    assert!(morph_weight(vertex, 14, far_camera, GRID) < 1.0);
}

#[test]
fn morph_weight_ignores_camera_altitude() {
    let vertex = RawPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let ground_camera = RawPosition {
        x: 280_000.0,
        y: 0.0,
        z: 0.0,
    };
    let high_camera = RawPosition {
        x: 280_000.0,
        y: 0.0,
        z: 10_000_000.0,
    };
    let weight = morph_weight(vertex, 15, ground_camera, GRID);

    assert!(weight > 0.0 && weight < 1.0);
    assert_eq!(weight, morph_weight(vertex, 15, high_camera, GRID));
}

#[test]
fn surface_uv_axis_modes_match_projection_branches() {
    assert_eq!(uv_axis_mode(0, 0), 0);
    assert_eq!(uv_axis_mode(0, 1), 0);
    assert_eq!(uv_axis_mode(1, 0), 3);
    assert_eq!(uv_axis_mode(1, 1), 2);
    assert_eq!(uv_axis_mode(2, 0), 2);
    assert_eq!(uv_axis_mode(2, 1), 3);
}

#[test]
fn group_b_references_preserve_packed_corner_targets() {
    let block = reference_block();
    let references = resolve_references(&block, 4);

    assert_eq!(&references[..4], &[None, None, None, None]);
    assert_eq!(
        &references[4..],
        GROUP_B_REFERENCES
            .iter()
            .map(|reference| reference.map(usize::from))
            .collect::<Vec<_>>()
            .as_slice()
    );
}

#[test]
fn coarse_group_b_collapse_keeps_two_consistent_cell_triangles() {
    let block = reference_block();
    let references = resolve_references(&block, 4);
    let corners = [
        [24.0_f32, -24.0],
        [-24.0, -24.0],
        [24.0, 24.0],
        [-24.0, 24.0],
    ];
    let mut areas = Vec::new();

    for triangle in &block.triangles {
        let oriented = orient_triangle(
            4,
            [
                usize::from(triangle.first),
                usize::from(triangle.second),
                usize::from(triangle.third),
            ],
        );
        let mapped = oriented.map(|index| references[index].unwrap_or(index));
        let first = corners[mapped[0]];
        let second = corners[mapped[1]];
        let third = corners[mapped[2]];
        let area = (second[0] - first[0]) * (third[1] - first[1])
            - (second[1] - first[1]) * (third[0] - first[0]);

        if area != 0.0 {
            areas.push(area);
        }
    }

    assert_eq!(areas.len(), 2);
    assert!(areas.iter().all(|area| area.signum() == areas[0].signum()));
    assert_eq!(
        areas.iter().map(|area| area.abs()).sum::<f32>() / 2.0,
        48.0 * 48.0
    );
}

/// Builds a four-corner block whose group-B references match a shared cell.
fn reference_block() -> GeometryBlockData {
    let vertex = |reference| TerrainVertex {
        raw_word: 0,
        x: 0,
        y: 0,
        z: 0,
        uv_selector_a: 0,
        uv_selector_b: 0,
        reference,
    };
    let mut references = vec![None; 4];
    references.extend(GROUP_B_REFERENCES);

    let triangle = |first, second, third| GeometryTriangle {
        first,
        second,
        third,
    };

    GeometryBlockData {
        offset: 0,
        group_a_count: 4,
        vertices: references.into_iter().map(vertex).collect(),
        triangles: vec![
            triangle(4, 5, 0),
            triangle(10, 5, 4),
            triangle(11, 10, 4),
            triangle(12, 10, 11),
            triangle(9, 12, 11),
            triangle(8, 12, 9),
            triangle(2, 8, 9),
            triangle(6, 4, 1),
            triangle(11, 4, 6),
            triangle(7, 11, 6),
            triangle(9, 11, 7),
            triangle(3, 9, 7),
            triangle(10, 8, 5),
            triangle(12, 8, 10),
        ],
    }
}

#[test]
fn reflected_cell_orientations_reverse_source_winding() {
    assert_eq!(orient_triangle(0, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(3, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(4, [0, 1, 2]), [0, 2, 1]);
    assert_eq!(orient_triangle(7, [0, 1, 2]), [0, 2, 1]);
}
