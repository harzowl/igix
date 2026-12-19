use igix_core::RawPosition;

use super::decode::morph_weight;
use super::groups::{TerrainLayer, mask_mode_for, uv_axis_mode};
use super::orient_triangle;

/// Retail default scene grid size used to evaluate morph weights.
const GRID: i32 = 163;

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
fn surface_uv_axis_modes_match_projection_branches() {
    assert_eq!(uv_axis_mode(0, 0), 0);
    assert_eq!(uv_axis_mode(0, 1), 0);
    assert_eq!(uv_axis_mode(1, 0), 3);
    assert_eq!(uv_axis_mode(1, 1), 2);
    assert_eq!(uv_axis_mode(2, 0), 2);
    assert_eq!(uv_axis_mode(2, 1), 3);
}

#[test]
fn reflected_cell_orientations_reverse_source_winding() {
    assert_eq!(orient_triangle(0, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(3, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(4, [0, 1, 2]), [0, 2, 1]);
    assert_eq!(orient_triangle(7, [0, 1, 2]), [0, 2, 1]);
}
