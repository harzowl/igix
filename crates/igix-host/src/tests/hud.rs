//! Debug HUD model formatting and frame-timing tests.

use igix_core::RenderPosition;
use igix_render::RenderSceneData;
use igix_world::WorldScene;

use crate::gameplay::{CameraPerspective, CameraPose, ViewerMode};
use crate::hud::{HudFrame, HudModel};
use crate::tests::approx;
use crate::tests::fixture;
use crate::timing::FrameTiming;

fn hud_for_fixture(world: &WorldScene, render: &RenderSceneData) -> HudModel {
    HudModel::new("location0/level1", &world.stats, &render.stats())
}

fn frame(captured: bool) -> HudFrame {
    HudFrame {
        mode: ViewerMode::Gameplay,
        view: CameraPerspective::FirstPerson,
        pose: CameraPose {
            position: RenderPosition {
                x: 1.5,
                y: -2.0,
                z: 3.25,
            },
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.25,
            speed: 12.5,
        },
        frame_time_seconds: 0.016,
        fps: 62.5,
        captured,
    }
}

#[test]
fn hud_formats_load_counts_camera_timing_status_and_hints() {
    let (world, render) = fixture::world_and_render();
    let model = hud_for_fixture(&world, &render);
    let text = model.format(&frame(false));

    assert!(text.contains("Mission: location0/level1"), "{text}");
    assert!(
        text.contains(
            "Load: tasks 12 | placements 6 (Building 2, EditRigidObj 3, Door 1) | HumanPlayer 1"
        ),
        "{text}"
    );
    assert!(
        text.contains("Assets: models 3 | textures 7 | mesh sections 8"),
        "{text}"
    );
    assert!(
        text.contains(
            "Terrain: cells 9 | triangles 15 | materials 4 | tile maps 2 | textures 5 | sky layers 2"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "Camera: position (1.50, -2.00, 3.25) m | yaw 90.0 deg | pitch 14.3 deg | speed 12.50 m/s"
        ),
        "{text}"
    );
    assert!(text.contains("Frame: 16.00 ms | 62.5 FPS"), "{text}");
    assert!(
        text.contains("Status: warnings 1 | errors 0 | latest: load reported 1 warning(s)"),
        "{text}"
    );
    assert!(
        text.contains("Hint: Click the focused window to capture the mouse"),
        "{text}"
    );

    let captured = model.format(&frame(true));

    assert!(
        captured.contains("Hint: Mouse captured - Esc releases"),
        "{captured}"
    );

    let clean_model = HudModel::new(
        "location0/level1",
        &igix_world::WorldStats::default(),
        &render.stats(),
    );
    let clean = clean_model.format(&frame(false));

    assert!(
        clean.contains("Status: warnings 0 | errors 0 | latest: none"),
        "{clean}"
    );
}

#[test]
fn hud_bounds_latest_diagnostic_to_one_short_line() {
    let (world, render) = fixture::world_and_render();
    let mut model = hud_for_fixture(&world, &render);
    let long = format!("{}\nsecond line", "x".repeat(200));

    model.set_latest_diagnostic(&long);

    let text = model.format(&frame(false));
    let status = text
        .lines()
        .find(|line| line.starts_with("Status:"))
        .expect("status line");
    let latest = status.split("latest: ").nth(1).expect("latest field");

    assert!(latest.ends_with("..."));
    assert_eq!(latest.chars().count(), 96);
    assert!(!text.contains("first line\nsecond"));
}

#[test]
fn frame_timing_smooths_valid_samples_and_ignores_invalid() {
    let mut timing = FrameTiming::new();

    assert!(approx(timing.frame_time_seconds(), 0.0));
    assert!(approx(timing.frames_per_second(), 0.0));

    timing.sample(0.02);

    assert!(approx(timing.frame_time_seconds(), 0.02));
    assert!(approx(timing.frames_per_second(), 50.0));

    timing.sample(0.04);

    assert!(approx(timing.frame_time_seconds(), 0.022));
    assert!(approx(timing.frames_per_second(), 1.0 / 0.022));

    timing.sample(f32::NAN);
    timing.sample(0.0);
    timing.sample(-1.0);

    assert!(approx(timing.frame_time_seconds(), 0.022));
}
