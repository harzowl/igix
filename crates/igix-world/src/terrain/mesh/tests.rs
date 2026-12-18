use igix_core::RawPosition;

use super::decode::morph_weight;
use super::groups::vertex_masks;
use super::orient_triangle;

#[test]
fn vertex_masks_crossfade_projections_and_parent_material() {
    assert_eq!(vertex_masks(3, 3, None, 0.0), (255, 0));
    assert_eq!(vertex_masks(3, 3, None, 0.5), (128, 127));
    assert_eq!(vertex_masks(3, 3, None, 1.0), (0, 255));
    assert_eq!(vertex_masks(2, 3, Some(2), 0.5), (64, 63));
    assert_eq!(vertex_masks(3, 3, Some(2), 0.5), (64, 64));
    assert_eq!(vertex_masks(4, 3, Some(2), 0.5), (0, 0));
}

#[test]
fn morph_weight_grows_with_camera_distance_and_clamps() {
    let origin = RawPosition {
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
        x: 200_000.0,
        y: 0.0,
        z: 0.0,
    };
    let far = RawPosition {
        x: 10_000_000.0,
        y: 0.0,
        z: 0.0,
    };

    assert_eq!(morph_weight(near, 15, origin), 0.0);

    let middle_weight = morph_weight(middle, 15, origin);

    assert!(middle_weight > 0.0 && middle_weight < 1.0);
    assert_eq!(morph_weight(far, 15, origin), 1.0);
}

#[test]
fn terrain_triangles_orient_upward() {
    let positions = [
        RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        RawPosition {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
        RawPosition {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
    ];

    assert_eq!(orient_triangle(&positions, [0, 1, 2]), [0, 1, 2]);
    assert_eq!(orient_triangle(&positions, [0, 2, 1]), [0, 1, 2]);
    assert_eq!(orient_triangle(&positions, [0, 0, 0]), [0, 0, 0]);
}
