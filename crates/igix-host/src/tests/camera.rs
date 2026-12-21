//! Free-fly camera control tests.

use std::f32::consts::FRAC_PI_2;

use bevy::math::Vec3;
use igix_core::RenderPosition;
use igix_render::RenderPositionExt;
use igix_settings::Controls;

use crate::camera::{CameraInput, FreeFlyCamera};
use crate::tests::approx;

fn camera_at_origin() -> FreeFlyCamera {
    FreeFlyCamera::new(
        RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        0.0,
        0.0,
        &Controls::default(),
    )
}

#[test]
fn camera_starts_at_spawn_pose_with_configured_speed() {
    let controls = Controls::default();
    let camera = FreeFlyCamera::new(
        RenderPosition {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
        0.5,
        0.1,
        &controls,
    );

    assert!(approx(camera.position().x, 1.0));
    assert!(approx(camera.position().y, 2.0));
    assert!(approx(camera.position().z, 3.0));
    assert!(approx(camera.yaw(), 0.5));
    assert!(approx(camera.pitch(), 0.1));
    assert!(approx(camera.base_speed(), 10.0));
    assert!(approx(camera.current_speed(), 10.0));
}

#[test]
fn camera_moves_forward_and_back_along_view_direction() {
    let mut camera = camera_at_origin();

    camera.advance(
        CameraInput {
            forward: 1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().z, 5.0));

    camera.advance(
        CameraInput {
            forward: -1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().z, 0.0));
}

#[test]
fn camera_strafes_and_moves_vertically() {
    let mut camera = camera_at_origin();

    camera.advance(
        CameraInput {
            right: 1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().x, -5.0));

    camera.advance(
        CameraInput {
            right: -1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().x, 0.0));

    camera.advance(
        CameraInput {
            up: 1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().y, 4.0));

    camera.advance(
        CameraInput {
            up: -1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().y, 0.0));
}

#[test]
fn camera_boost_scales_horizontal_speed_and_reports_current_speed() {
    let mut camera = camera_at_origin();

    camera.advance(
        CameraInput {
            forward: 1.0,
            boost: true,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().z, 20.0));
    assert!(approx(camera.current_speed(), 40.0));

    camera.advance(
        CameraInput {
            up: 1.0,
            boost: true,
            ..CameraInput::default()
        },
        0.5,
    );

    assert!(approx(camera.position().y, 4.0));
    assert!(approx(camera.position().z, 20.0));
}

#[test]
fn camera_look_turns_right_and_clamps_pitch() {
    let mut camera = camera_at_origin();

    camera.apply_look(100.0, 0.0);

    assert!(camera.yaw() < 0.0);

    let forward = camera
        .position()
        .to_bevy_transform(camera.yaw(), camera.pitch())
        .rotation
        * Vec3::NEG_Z;

    assert!(forward.x < 0.0);

    camera.apply_look(0.0, -100_000.0);

    assert!(approx(camera.pitch(), FRAC_PI_2 - 0.01));

    camera.apply_look(0.0, 200_000.0);

    assert!(approx(camera.pitch(), -(FRAC_PI_2 - 0.01)));
}

#[test]
fn inverted_mouse_look_reverses_pitch_direction() {
    let controls = Controls {
        mouse_invert: true,
        ..Controls::default()
    };

    let mut camera = FreeFlyCamera::new(
        RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        0.0,
        0.0,
        &controls,
    );

    camera.apply_look(0.0, -100.0);

    assert!(camera.pitch() < 0.0);
}

#[test]
fn wheel_speed_adjusts_multiplicatively_within_limits() {
    let mut camera = camera_at_origin();

    camera.adjust_speed(1.0);

    assert!(approx(camera.base_speed(), 12.5));

    camera.adjust_speed(-1.0);

    assert!(approx(camera.base_speed(), 10.0));

    camera.adjust_speed(100.0);

    assert!(approx(camera.base_speed(), 200.0));

    camera.adjust_speed(-100.0);

    assert!(approx(camera.base_speed(), 1.0));

    camera.adjust_speed(f32::NAN);

    assert!(approx(camera.base_speed(), 1.0));
}

#[test]
fn diagonal_movement_stays_unit_length_and_rejects_bad_delta() {
    let mut camera = camera_at_origin();

    camera.advance(
        CameraInput {
            forward: 1.0,
            right: 1.0,
            ..CameraInput::default()
        },
        0.5,
    );

    let x = camera.position().x;
    let z = camera.position().z;
    let distance = (x * x + z * z).sqrt();

    assert!(approx(distance, 5.0));

    camera.advance(CameraInput::default(), f32::NAN);
    camera.advance(
        CameraInput {
            forward: f32::NAN,
            ..CameraInput::default()
        },
        1.0,
    );

    assert!(camera.position().x.is_finite());
    assert!(approx(camera.current_speed(), 10.0));
}
