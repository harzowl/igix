use igix_core::{RawPosition, RenderPosition};
use igix_formats_terrain::TerrainVertex;

use super::decode::morph_weight;
use super::groups::{TerrainLayer, mask_mode_for, uv_axis_mode};
use super::orient_triangle;
use super::references::resolve_references;
use crate::geometry::AxisAlignedBounds;
use crate::terrain::TerrainCell;
use crate::terrain::source::GeometryBlockData;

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
fn boundary_group_b_references_share_one_corner_across_adjacent_cells() {
    let (base_a, base_b) = boundary_bases();

    // Cell A's shared midpoint references its west corner; cell B's references
    // its east corner. The shared edge must resolve to the same world corner in
    // both cells so morphing cannot pull the edge apart.
    let references_a = resolve_references(
        &boundary_cell(1, 0.0),
        &test_block([Some(1), Some(0)]),
        4,
        &base_a,
    );
    let references_b = resolve_references(
        &boundary_cell(2, 65_536.0),
        &test_block([Some(1), Some(3)]),
        4,
        &base_b,
    );

    let corner_a = references_a[4].expect("shared boundary reference");
    let corner_b = references_b[4].expect("shared boundary reference");

    assert_eq!(base_a[corner_a], base_b[corner_b]);
    assert_eq!(references_a[5], Some(0));
    assert_eq!(references_b[5], Some(3));
}

/// Builds a level-15 cell fixture shifted along raw Y.
fn boundary_cell(index: usize, center_y: f64) -> TerrainCell {
    let zero = RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    TerrainCell {
        index,
        parent: None,
        level: 15,
        orientation: 0,
        active_mask: 0,
        center_raw: RawPosition {
            x: 0.0,
            y: center_y,
            z: 0.0,
        },
        center_local: zero,
        half_extent: 8.0,
        bounds: AxisAlignedBounds {
            min: zero,
            max: zero,
        },
        geometry_offset: Some(0),
        geometry_block_index: Some(0),
        leaf: false,
    }
}

/// Builds a four-corner block with shared-edge and interior group-B vertices.
fn test_block(references: [Option<u8>; 2]) -> GeometryBlockData {
    let vertex = |reference| TerrainVertex {
        raw_word: 0,
        x: 0,
        y: 0,
        z: 0,
        uv_selector_a: 0,
        uv_selector_b: 0,
        reference,
    };

    GeometryBlockData {
        offset: 0,
        group_a_count: 4,
        vertices: vec![
            vertex(None),
            vertex(None),
            vertex(None),
            vertex(None),
            vertex(references[0]),
            vertex(references[1]),
        ],
        triangles: vec![],
    }
}

/// Builds raw corner and group-B positions for two adjacent level-15 cells.
fn boundary_bases() -> ([RawPosition; 6], [RawPosition; 6]) {
    let half = 32_768.0_f64;
    let raw = |x, y| RawPosition { x, y, z: 0.0 };

    (
        [
            raw(half, half),
            raw(-half, half),
            raw(half, -half),
            raw(-half, -half),
            raw(0.0, half),
            raw(0.0, 0.0),
        ],
        [
            raw(-half, half),
            raw(half, half),
            raw(-half, half * 3.0),
            raw(half, half * 3.0),
            raw(0.0, half),
            raw(0.0, half * 2.0),
        ],
    )
}

#[test]
fn reflected_cell_orientations_reverse_source_winding() {
    assert_eq!(orient_triangle(0, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(3, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(4, [0, 1, 2]), [0, 2, 1]);
    assert_eq!(orient_triangle(7, [0, 1, 2]), [0, 2, 1]);
}
