//! Synthetic unit tests for transform math, world assembly, terrain and failures.

use igix_core::RenderPosition;
use igix_mission::OrientationAngles;

use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};

/// Builds a rotation from raw Euler triple components.
fn raw_rotation(first: f32, second: f32, third: f32) -> SceneRotation {
    SceneRotation::from_raw_angles(OrientationAngles {
        first,
        second,
        third,
    })
}

/// Asserts one rotated direction matches expected engine components.
fn assert_rotated(rotation: SceneRotation, input: [f32; 3], expected: [f32; 3]) {
    let rotated = rotation.rotate_direction(SceneDirection {
        x: input[0],
        y: input[1],
        z: input[2],
    });

    assert!((rotated.x - expected[0]).abs() < 1.0e-6);
    assert!((rotated.y - expected[1]).abs() < 1.0e-6);
    assert!((rotated.z - expected[2]).abs() < 1.0e-6);
}

#[test]
fn raw_euler_angles_map_through_engine_axes_for_each_rotation() {
    let quarter = std::f32::consts::FRAC_PI_2;

    assert_rotated(
        raw_rotation(0.0, 0.0, quarter),
        [1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
    );
    assert_rotated(
        raw_rotation(quarter, 0.0, 0.0),
        [0.0, 0.0, -1.0],
        [0.0, 1.0, 0.0],
    );
    assert_rotated(
        raw_rotation(0.0, quarter, 0.0),
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
    );
}

#[test]
fn raw_euler_angles_apply_x_then_y_then_z_order() {
    let quarter = std::f32::consts::FRAC_PI_2;
    let rocket = raw_rotation(3.0 * quarter, quarter, 0.0);

    assert_rotated(rocket, [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
}

#[test]
fn raw_attachment_basis_and_composed_transform_map_engine_axes() {
    let identity = SceneRotation::from_raw_basis([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let point = identity.rotate_position(RenderPosition {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    });

    assert!((point.x - 1.0).abs() < 1.0e-5);
    assert!((point.y - 2.0).abs() < 1.0e-5);
    assert!((point.z - 3.0).abs() < 1.0e-5);

    let quarter = SceneRotation::from_raw_basis([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let rotated = quarter.rotate_position(RenderPosition {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    });

    assert!(rotated.x.abs() < 1.0e-5);
    assert!(rotated.y.abs() < 1.0e-5);
    assert!((rotated.z - 1.0).abs() < 1.0e-5);
}

#[test]
fn attachment_composition_maps_local_translation_and_rotation() {
    let quarter = SceneRotation::from_raw_basis([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let parent = SceneTransform {
        translation: RenderPosition {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        rotation: SceneRotation::from_raw_angles(OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: std::f32::consts::FRAC_PI_2,
        }),
    };
    let child = parent.compose(
        RenderPosition {
            x: 2.0,
            y: 1.0,
            z: 0.0,
        },
        quarter,
    );

    assert!((child.translation.x - 10.0).abs() < 1.0e-5);
    assert!((child.translation.y - 1.0).abs() < 1.0e-5);
    assert!((child.translation.z + 2.0).abs() < 1.0e-5);

    let combined = child.rotation.rotate_position(RenderPosition {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    });
    let expected = parent.rotation.rotate_position(RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    });

    assert!((combined.x - expected.x).abs() < 1.0e-5);
    assert!((combined.y - expected.y).abs() < 1.0e-5);
    assert!((combined.z - expected.z).abs() < 1.0e-5);
}
