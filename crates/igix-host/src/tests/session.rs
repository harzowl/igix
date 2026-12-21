//! Session preparation, settings wiring and window default tests.

use std::path::PathBuf;

use bevy::input::ButtonInput;
use bevy::prelude::KeyCode;
use bevy::window::{CursorGrabMode, CursorOptions, PresentMode};
use igix_settings::Settings;

use crate::session::ViewerSession;
use crate::tests::approx;
use crate::tests::fixture;
use crate::window::sync_cursor;

fn settings_with_mission(mission: &str) -> Settings {
    let mut settings = Settings::default();

    settings.paths.game_dir = PathBuf::from("synthetic-data");
    settings.viewer.mission = mission.to_owned();

    settings
}

#[test]
fn prepare_wires_settings_into_window_camera_hud_and_hints() {
    let (world, render) = fixture::world_and_render();
    let mut settings = settings_with_mission("location0/level2");

    settings.controls.move_speed = 33.0;
    settings.controls.boost_multiplier = 3.0;
    settings.hud.visible = false;
    settings.display.width = 1600;
    settings.display.height = 900;
    settings.display.vsync = false;
    settings.display.gamma = 1.5;
    settings.controls.mouse_invert = true;

    let session = ViewerSession::builder()
        .settings(settings)
        .world(&world)
        .render_scene(render)
        .build()
        .expect("valid session");
    let window = session.window_config();
    let text = session.initial_hud_text();

    assert_eq!(window.title, "IGIX - location0/level2");
    assert_eq!(window.width, 1600);
    assert_eq!(window.height, 900);
    assert!(!window.vsync);
    assert!(approx(session.state().camera.yaw(), 0.5));
    assert!(approx(session.state().camera.pitch(), 0.1));
    assert!(approx(session.state().camera.current_speed(), 33.0));
    assert!(approx(session.state().display_gamma, 1.5));
    assert!(!session.state().input.hud_visible());
    assert!(text.contains("Mission: location0/level2"), "{text}");
    assert!(text.contains("tasks 12"), "{text}");
    assert!(text.contains("speed 33.00 m/s"), "{text}");
    assert!(text.contains("Frame: 0.00 ms | 0.0 FPS"), "{text}");
    assert!(
        text.contains("Hint: Click the focused window to capture the mouse"),
        "{text}"
    );
}

#[test]
fn default_window_config_is_resizable_1280x720_vsync_with_mission_title() {
    let (world, render) = fixture::world_and_render();
    let session = ViewerSession::builder()
        .settings(settings_with_mission("location0/level1"))
        .world(&world)
        .render_scene(render)
        .build()
        .expect("valid session");
    let config = session.window_config();
    let window = config.to_bevy_window();

    assert_eq!(config.width, 1280);
    assert_eq!(config.height, 720);
    assert!(config.vsync);
    assert_eq!(window.title, "IGIX - location0/level1");
    assert_eq!(window.present_mode, PresentMode::AutoVsync);
    assert!(window.resizable);
    assert!(approx(window.resolution.width(), 1280.0));
    assert!(approx(window.resolution.height(), 720.0));

    let mut disabled = settings_with_mission("location0/level1");

    disabled.display.vsync = false;

    let (second_world, second_render) = fixture::world_and_render();
    let no_vsync = ViewerSession::builder()
        .settings(disabled)
        .world(&second_world)
        .render_scene(second_render)
        .build()
        .expect("valid session");

    assert_eq!(
        no_vsync.window_config().to_bevy_window().present_mode,
        PresentMode::AutoNoVsync
    );
}

#[test]
fn prepare_rejects_invalid_settings_before_window_or_state() {
    let (world, render) = fixture::world_and_render();
    let mut invalid_mission = settings_with_mission("../level1");
    let error = ViewerSession::builder()
        .settings(invalid_mission.clone())
        .world(&world)
        .render_scene(render.clone())
        .build()
        .expect_err("invalid mission");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "viewer.mission");
    assert!(error.to_string().contains("invalid mission path"));

    invalid_mission.viewer.mission = "location0/level1".to_owned();
    invalid_mission.controls.move_speed = 0.0;

    let error = ViewerSession::builder()
        .settings(invalid_mission)
        .world(&world)
        .render_scene(render)
        .build()
        .expect_err("invalid speed");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "controls.move_speed");
    assert!(error.to_string().contains("greater than 0"));
}

#[test]
fn prepare_applies_configured_input_and_rejects_invalid_tokens() {
    let (world, render) = fixture::world_and_render();
    let mut settings = settings_with_mission("location0/level1");

    settings.inputs.move_up = "Up".to_owned();

    let session = ViewerSession::builder()
        .settings(settings)
        .world(&world)
        .render_scene(render)
        .build()
        .expect("configured input session");
    let mut keys = ButtonInput::<KeyCode>::default();

    keys.press(KeyCode::ArrowUp);

    assert!(
        session
            .state()
            .input_bindings
            .player_input(&keys, None, true)
            .forward
    );

    let (invalid_world, invalid_render) = fixture::world_and_render();
    let mut invalid = settings_with_mission("location0/level1");

    invalid.inputs.fire = "MouseUnknown".to_owned();

    let error = ViewerSession::builder()
        .settings(invalid)
        .world(&invalid_world)
        .render_scene(invalid_render)
        .build()
        .expect_err("invalid configured input");

    assert_eq!(error.stage(), igix_core::DiagnosticStage::Settings);
    assert_eq!(error.input(), "inputs.fire");
    assert!(error.reason().contains("MouseUnknown"));
}

#[test]
fn cursor_options_follow_capture_state_without_cursor_warp() {
    let mut cursor = CursorOptions::default();

    sync_cursor(&mut cursor, true);
    assert!(!cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::Locked);

    sync_cursor(&mut cursor, false);
    assert!(cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::None);
}
