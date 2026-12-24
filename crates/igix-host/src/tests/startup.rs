//! Startup HUD style and camera stack tests.

use bevy::app::{App, Startup};
use bevy::camera::ClearColorConfig;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::{Camera, Commands, Entity, Res, ResMut, Resource, With, Without};
use igix_core::RenderPosition;
use igix_render::{RenderSceneData, VIEW_MODEL_RENDER_LAYER, ViewModelCamera};
use igix_settings::Settings;

use crate::camera::FreeFlyCamera;
use crate::hud::HudModel;
use crate::input_map::PlayerInputBindings;
use crate::runtime::startup::{
    HUD_ALEXANDRIA_FONT_ASSET, HUD_ARIMO_FONT_ASSET, HUD_KELLY_SLAB_FONT_ASSET, gamma_grading,
    hud_text_shadow, spawn_camera,
};
use crate::runtime::{ViewerCamera, ViewerState};
use crate::tests::fixture;

#[derive(Resource, Default)]
struct SpawnedUiCamera(Option<Entity>);

fn spawn_camera_system(
    mut commands: Commands,
    state: Res<ViewerState>,
    scene: Res<RenderSceneData>,
    mut spawned: ResMut<SpawnedUiCamera>,
) {
    spawned.0 = Some(spawn_camera(&mut commands, &state, &scene));
}

/// Builds one default viewer state and render scene for camera startup tests.
fn viewer_state_fixture() -> (ViewerState, RenderSceneData) {
    let (world, render) = fixture::world_and_render();
    let settings = Settings::default();
    let bindings =
        PlayerInputBindings::from_config_and_profile(&settings.inputs, &settings.actions, None)
            .expect("default input bindings");
    let camera = FreeFlyCamera::new(
        RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        0.0,
        0.0,
        &settings.controls,
    );
    let hud = HudModel::new(
        "location0/level1",
        &world.presentation.stats,
        &render.stats(),
    );
    let state = ViewerState::new(camera, false, hud, bindings, settings.display.gamma);

    (state, render)
}

#[test]
fn spawned_ui_camera_is_topmost_view_model_overlay() {
    let (state, render) = viewer_state_fixture();
    let mut app = App::new();

    app.insert_resource(state);
    app.insert_resource(render);
    app.init_resource::<SpawnedUiCamera>();
    app.add_systems(Startup, spawn_camera_system);
    app.update();

    let ui_camera = app
        .world()
        .resource::<SpawnedUiCamera>()
        .0
        .expect("spawned UI camera");

    assert!(app.world().get::<ViewModelCamera>(ui_camera).is_some());

    let overlay = app
        .world()
        .get::<Camera>(ui_camera)
        .expect("overlay camera");

    assert_eq!(overlay.order, 1);
    assert!(matches!(overlay.clear_color, ClearColorConfig::None));
    assert_eq!(
        app.world().get::<RenderLayers>(ui_camera),
        Some(&RenderLayers::layer(VIEW_MODEL_RENDER_LAYER))
    );

    let mut world_cameras = app
        .world_mut()
        .query_filtered::<Entity, (With<ViewerCamera>, Without<ViewModelCamera>)>();
    let world_camera = world_cameras
        .iter(app.world())
        .next()
        .expect("world camera");

    assert_ne!(world_camera, ui_camera);
    assert_eq!(
        app.world()
            .get::<Camera>(world_camera)
            .expect("world camera")
            .order,
        0
    );
}

#[test]
fn display_gamma_grades_only_non_neutral_values() {
    assert!(gamma_grading(0.0).is_none());
    assert!(gamma_grading(f32::NAN).is_none());
    assert!(gamma_grading(1.0).is_none());

    let grading = gamma_grading(1.5).expect("non-neutral gamma grading");

    assert_eq!(grading.shadows.gamma, 1.5);
    assert_eq!(grading.midtones.gamma, 1.5);
    assert_eq!(grading.highlights.gamma, 1.5);
}

#[test]
fn hud_text_shadow_stays_close_to_text() {
    let shadow = hud_text_shadow();

    assert_eq!(shadow.offset.x, 2.0);
    assert_eq!(shadow.offset.y, 2.0);
}

#[test]
fn hud_uses_embedded_alexandria_primary_font() {
    assert_eq!(
        HUD_ALEXANDRIA_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/alexandria.ttf"
    );

    let bytes = include_bytes!("../runtime/fonts/alexandria.ttf");

    assert!(bytes.len() > 1024);
    assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    assert!(include_str!("../runtime/fonts/Alexandria.txt").contains("Hank Gillette"));
}

#[test]
fn hud_uses_embedded_kelly_slab_primary_font() {
    assert_eq!(
        HUD_KELLY_SLAB_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/kelly_slab.ttf"
    );

    assert_embedded_ofl_font(
        include_bytes!("../runtime/fonts/kelly_slab.ttf"),
        include_str!("../runtime/fonts/KellySlab.txt"),
        "Denis Masharov",
    );
}

#[test]
fn hud_uses_embedded_arimo_secondary_font() {
    assert_eq!(
        HUD_ARIMO_FONT_ASSET,
        "embedded://igix_host/runtime/fonts/arimo.ttf"
    );

    assert_embedded_ofl_font(
        include_bytes!("../runtime/fonts/arimo.ttf"),
        include_str!("../runtime/fonts/Arimo.txt"),
        "The Arimo Project Authors",
    );
}

fn assert_embedded_ofl_font(bytes: &[u8], license: &str, copyright: &str) {
    assert!(bytes.len() > 1024);
    assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    assert!(license.contains(copyright));
    assert!(license.contains("SIL OPEN FONT LICENSE Version 1.1"));
}
