use bevy::math::Vec3;
use bevy::prelude::{
    GlobalTransform, OrthographicProjection, PerspectiveProjection, Projection, Transform,
};
use igix_core::RenderPosition;
use igix_world::{PlayerSpawn, SceneDirection};

use crate::camera::{
    CameraBasis, CameraSnapshot, baseline_fov_y_radians, baseline_projection, camera_transform,
    camera_transform_from_basis, spawn_camera_transform,
};
use crate::tests::approx;

#[test]
fn baseline_projection_uses_wide_aspect_vertical_fov() {
    let fov = baseline_fov_y_radians();

    assert!(approx(fov.to_degrees(), 73.739_8));
    assert!(approx((fov * 0.5).tan(), 0.75));

    let Projection::Perspective(projection) = baseline_projection() else {
        panic!("perspective projection expected");
    };

    assert!(approx(projection.fov, fov));
    assert!(approx(projection.aspect_ratio, 1.0));
    assert!(approx(projection.near, 0.1));
    assert!(approx(projection.far, 1_000_000.0));
}

#[test]
fn camera_transform_faces_yaw_direction_with_level_horizon() {
    let transform = camera_transform(
        RenderPosition {
            x: 3.0,
            y: 2.0,
            z: -4.0,
        },
        std::f32::consts::FRAC_PI_2,
        0.0,
    );
    let forward = transform.rotation * Vec3::NEG_Z;
    let right = transform.rotation * Vec3::X;
    let up = transform.rotation * Vec3::Y;

    assert!(approx(transform.translation.x, 3.0));
    assert!(approx(transform.translation.y, 2.0));
    assert!(approx(transform.translation.z, -4.0));
    assert!(approx(forward.x, 1.0) && approx(forward.y, 0.0) && approx(forward.z, 0.0));
    assert!(approx(right.z, 1.0) && approx(right.x, 0.0));
    assert!(approx(up.y, 1.0));
}

#[test]
fn basis_camera_transform_matches_yaw_pitch_camera_axes() {
    let position = RenderPosition {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    };
    let yaw = 0.7_f32;
    let pitch = -0.2_f32;
    let yaw_transform = camera_transform(position, yaw, pitch);
    let forward = yaw_transform.rotation * Vec3::NEG_Z;
    let expected_up = yaw_transform.rotation * Vec3::Y;
    let basis = CameraBasis {
        forward: SceneDirection {
            x: forward.x,
            y: forward.y,
            z: forward.z,
        },
        up: SceneDirection {
            x: expected_up.x,
            y: expected_up.y,
            z: expected_up.z,
        },
    };
    let basis_transform = camera_transform_from_basis(position, basis);
    let basis_forward = basis_transform.rotation * Vec3::NEG_Z;
    let basis_right = basis_transform.rotation * Vec3::X;
    let basis_up = basis_transform.rotation * Vec3::Y;
    let expected_right = yaw_transform.rotation * Vec3::X;

    assert!(approx(basis_transform.translation.x, 1.0));
    assert!(approx(basis_transform.translation.y, 2.0));
    assert!(approx(basis_transform.translation.z, 3.0));

    for axis in 0..3 {
        assert!(approx(basis_forward[axis], forward[axis]));
        assert!(approx(basis_right[axis], expected_right[axis]));
        assert!(approx(basis_up[axis], expected_up[axis]));
    }
}

#[test]
fn spawn_camera_transform_and_camera_snapshot_preserve_pose_values() {
    let spawn = PlayerSpawn {
        model: "player".to_owned(),
        team: 1,
        source_raw: igix_core::RawPosition::ZERO,
        render_position: RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        camera_yaw: 0.0,
        camera_pitch: 0.0,
    };
    let transform = spawn_camera_transform(&spawn);
    let snapshot = CameraSnapshot::from_transform(&transform, 16.0 / 9.0);

    assert!(approx(snapshot.position.x, 0.0));
    assert!(approx(snapshot.forward.z, 1.0));
    assert!(approx(snapshot.right.x, -1.0));
    assert!(approx(snapshot.up.y, 1.0));
    assert!(approx(snapshot.aspect, 16.0 / 9.0));
    assert!(approx(snapshot.tan_half_fov_y, 0.75));

    let live = CameraSnapshot::from_camera(
        &GlobalTransform::from(Transform::from_translation(Vec3::new(1.0, 2.0, 3.0))),
        &Projection::Perspective(PerspectiveProjection {
            fov: 1.2,
            aspect_ratio: 2.0,
            ..Default::default()
        }),
    )
    .expect("perspective snapshot");

    assert!(approx(live.position.x, 1.0));
    assert!(approx(live.aspect, 2.0));
    assert!(approx(live.tan_half_fov_y, 0.6_f32.tan()));
    assert!(
        CameraSnapshot::from_camera(
            &GlobalTransform::default(),
            &Projection::Orthographic(OrthographicProjection::default_3d())
        )
        .is_none()
    );
}
