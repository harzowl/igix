//! Gameplay mode, perspective and player camera tests.

use igix_core::RenderPosition;
use igix_settings::Settings;

use crate::camera::{CameraInput, FreeFlyCamera};
use crate::gameplay::{
    CameraPerspective, GameplayCamera, PLAYER_EYE_HEIGHT, PLAYER_RUN_SPEED, PLAYER_WALK_SPEED,
    THIRD_PERSON_DISTANCE, ViewerMode,
};
use crate::session::ViewerSession;
use crate::tests::approx;
use crate::tests::fixture;

fn spawn_eye() -> RenderPosition {
    RenderPosition {
        x: 0.0,
        y: PLAYER_EYE_HEIGHT,
        z: 0.0,
    }
}

#[test]
fn gameplay_camera_uses_eye_and_third_person_offsets() {
    let mut camera = GameplayCamera::new(spawn_eye(), 0.0, 0.0);

    let first = camera.camera_pose(CameraPerspective::FirstPerson);

    assert!(approx(first.position.x, 0.0));
    assert!(approx(first.position.y, PLAYER_EYE_HEIGHT));
    assert!(approx(first.position.z, 0.0));
    assert_eq!(first.yaw, 0.0);

    let third = camera.camera_pose(CameraPerspective::ThirdPerson);

    assert!(approx(third.position.x, -0.35));
    assert!(approx(third.position.y, PLAYER_EYE_HEIGHT + 0.35));
    assert!(approx(third.position.z, -THIRD_PERSON_DISTANCE));

    camera.apply_look(100.0, -100_000.0, 0.0022);

    assert!(camera.yaw() < 0.0);
    assert!(camera.pitch() > 1.5);
}

#[test]
fn gameplay_camera_walks_runs_and_ignores_vertical_and_wheel_input() {
    let mut camera = GameplayCamera::new(spawn_eye(), 0.0, 0.0);

    camera.advance(
        CameraInput {
            forward: 1.0,
            right: 1.0,
            up: 1.0,
            boost: false,
            wheel_notches: 10.0,
            ..CameraInput::default()
        },
        0.5,
        0.0022,
    );

    let feet = camera.feet();

    assert!(approx(feet.y, 0.0));
    assert!(approx(
        (feet.x * feet.x + feet.z * feet.z).sqrt(),
        PLAYER_WALK_SPEED * 0.5
    ));
    assert!(approx(camera.current_speed(), PLAYER_WALK_SPEED));

    camera.advance(
        CameraInput {
            forward: 1.0,
            boost: true,
            ..CameraInput::default()
        },
        1.0,
        0.0022,
    );

    assert!(approx(camera.current_speed(), PLAYER_RUN_SPEED));
    assert!(approx(camera.feet().y, 0.0));
}

#[test]
fn mode_toggles_hand_off_free_fly_pose_and_restore_player() {
    let (world, render) = fixture::world_and_render();
    let mut settings = Settings::default();

    settings.paths.game_dir = std::path::PathBuf::from("synthetic-data");

    let mut session = ViewerSession::prepare(settings, &world, render).expect("valid session");
    let state = session.state_mut();

    assert_eq!(state.mode, ViewerMode::Gameplay);

    let gameplay_pose = state.active_pose();

    state.toggle_perspective();
    assert_eq!(state.perspective, CameraPerspective::ThirdPerson);

    let third_pose = state.active_pose();

    assert_ne!(gameplay_pose.position, third_pose.position);

    state.toggle_free_fly();
    assert_eq!(state.mode, ViewerMode::FreeFly);
    assert!(approx(
        state.active_pose().position.x,
        gameplay_pose.position.x
    ));
    assert!(approx(
        state.active_pose().position.y,
        gameplay_pose.position.y
    ));
    assert!(approx(
        state.active_pose().position.z,
        gameplay_pose.position.z
    ));

    state.toggle_free_fly();
    assert_eq!(state.mode, ViewerMode::Gameplay);
    assert_eq!(state.perspective, CameraPerspective::ThirdPerson);

    state.toggle_debug();
    assert!(state.debug_visible);
    assert!(state.hud_text().contains("Load:"));
    state.toggle_debug();
    assert!(!state.debug_visible);
    assert!(state.hud_text().contains("Mode: Gameplay"));
}

#[test]
fn free_fly_camera_exposes_sensitivity_and_pose_handoff() {
    let mut camera = FreeFlyCamera::new(
        RenderPosition {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
        0.2,
        0.1,
        &Settings::default().controls,
    );

    camera.set_pose(
        RenderPosition {
            x: 4.0,
            y: 5.0,
            z: 6.0,
        },
        0.4,
        -0.2,
    );

    assert!(approx(camera.position().x, 4.0));
    assert!(approx(camera.yaw(), 0.4));
    assert!(approx(camera.pitch(), -0.2));
    assert!(approx(
        camera.mouse_sensitivity(),
        Settings::default().controls.mouse_sensitivity
    ));
}
