//! Startup systems that initialize capture and spawn the camera and HUD.

use bevy::asset::AssetServer;
use bevy::camera::{ClearColorConfig, CompositingSpace};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::query::QueryData;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::prelude::Assets;
use bevy::prelude::{
    Camera, Camera3d, Commands, Entity, Handle, Node, Res, ResMut, Single, Text, TextColor,
    TextFont, TextShadow, UiRect, UiTargetCamera, Visibility, With, px,
};
use bevy::text::{Font, FontSize, FontSource};
use bevy::window::{CursorOptions, PrimaryWindow, Window};
use igix_render::{RenderSceneData, baseline_projection, camera_transform};
use igix_world::SceneColor;

use crate::cutscene_filter::CutsceneFilterMaterial;
use crate::runtime::{HudRoot, HudText, ViewerCamera, ViewerState};
use crate::window::sync_cursor;

/// Embedded path of the English primary HUD font.
pub(crate) const HUD_ALEXANDRIA_FONT_ASSET: &str =
    "embedded://igix_host/runtime/fonts/alexandria.ttf";

/// Embedded path of the other-language primary HUD font.
pub(crate) const HUD_KELLY_SLAB_FONT_ASSET: &str =
    "embedded://igix_host/runtime/fonts/kelly_slab.ttf";

/// Embedded path of the secondary HUD font.
pub(crate) const HUD_ARIMO_FONT_ASSET: &str = "embedded://igix_host/runtime/fonts/arimo.ttf";

/// HUD text size in logical pixels.
const HUD_FONT_SIZE_PX: f32 = 24.0;

/// Captures the pointer on ready if the window already has focus.
pub(crate) fn initialize_capture(
    mut state: ResMut<ViewerState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut cursor: Single<&mut CursorOptions>,
) {
    state.input.initialize(window.focused);
    sync_cursor(&mut cursor, state.input.captured());
}

/// Primary window entity and component read during viewer startup.
#[derive(QueryData)]
pub(crate) struct PrimaryWindowQuery {
    /// Window entity receiving the installed system cursor.
    pub(crate) entity: Entity,

    /// Primary window supplying focus state and physical overlay dimensions.
    pub(crate) window: &'static Window,
}

/// Spawns the camera and debug HUD after capture state is initialized.
pub(crate) fn spawn_viewer_scene(
    mut commands: Commands,
    state: Res<ViewerState>,
    scene: Res<RenderSceneData>,
    asset_server: Res<AssetServer>,
    window: Single<PrimaryWindowQuery, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut filter_materials: ResMut<Assets<CutsceneFilterMaterial>>,
) {
    let window_entity = window.entity;
    let display_height = window.window.physical_height();
    let camera = spawn_camera(&mut commands, &state, &scene);
    let english_primary = asset_server.load::<Font>(HUD_ALEXANDRIA_FONT_ASSET);
    let other_language_primary = asset_server.load::<Font>(HUD_KELLY_SLAB_FONT_ASSET);
    let secondary = asset_server.load::<Font>(HUD_ARIMO_FONT_ASSET);

    let gameplay_font = FontSource::list([
        FontSource::Handle(english_primary.clone()),
        FontSource::Handle(other_language_primary.clone()),
        FontSource::Handle(secondary.clone()),
    ]);
    let overlay_font = FontSource::Handle(secondary.clone());

    crate::gameplay_hud::spawn_gameplay_hud(
        &mut commands,
        camera,
        &scene,
        &mut images,
        gameplay_font.clone(),
    );
    crate::cutscene_overlay::spawn_cutscene_overlay(
        &mut commands,
        camera,
        &mut filter_materials,
        &mut images,
        display_height,
        overlay_font,
    );
    crate::status_hud::spawn_status_hud(&mut commands, camera, &scene, &mut images, gameplay_font);
    crate::pause_ui::spawn_pause_menu(
        &mut commands,
        camera,
        english_primary.clone(),
        secondary.clone(),
    );
    spawn_hud(
        &mut commands,
        camera,
        &state,
        english_primary,
        other_language_primary,
        secondary,
    );
    crate::cursor::install_system_cursor(&mut commands, window_entity, &scene, &mut images);
}

/// Spawns the host-owned perspective camera with the legacy render setup.
fn spawn_camera(commands: &mut Commands, state: &ViewerState, scene: &RenderSceneData) -> Entity {
    let transform = camera_transform(
        state.camera.position(),
        state.camera.yaw(),
        state.camera.pitch(),
    );
    let clear = clear_colour(scene.clear_colour());
    let camera = Camera {
        clear_color: ClearColorConfig::Custom(clear),
        ..Camera::default()
    };

    commands
        .spawn((
            Camera3d::default(),
            camera,
            CompositingSpace::Srgb,
            baseline_projection(),
            Tonemapping::None,
            DebandDither::Disabled,
            transform,
            ViewerCamera,
        ))
        .id()
}

/// Converts a display-space sky clear colour into a Bevy colour.
fn clear_colour(colour: SceneColor) -> bevy::prelude::Color {
    let rgba = colour.to_rgba8(255);

    bevy::prelude::Color::srgb_u8(rgba.red, rgba.green, rgba.blue)
}

/// Returns the compact drop shadow used to keep HUD text legible.
pub(crate) fn hud_text_shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(2.0),
        ..TextShadow::default()
    }
}

/// Spawns the text-only HUD overlay targeted at the host camera.
fn spawn_hud(
    commands: &mut Commands,
    camera: Entity,
    state: &ViewerState,
    english_primary: Handle<Font>,
    other_language_primary: Handle<Font>,
    secondary: Handle<Font>,
) {
    let visibility = if state.input.hud_visible() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let text = state.hud_text();
    let font = FontSource::list([
        FontSource::Handle(english_primary),
        FontSource::Handle(other_language_primary),
        FontSource::Handle(secondary),
    ]);

    commands
        .spawn((
            Node {
                top: px(12.0),
                left: px(12.0),
                padding: UiRect::all(px(8.0)),
                ..crate::ui::absolute_node()
            },
            UiTargetCamera(camera),
            visibility,
            HudRoot,
        ))
        .with_child((
            Text::new(text),
            TextFont::from(font).with_font_size(FontSize::Px(HUD_FONT_SIZE_PX)),
            TextColor(bevy::prelude::Color::WHITE),
            hud_text_shadow(),
            HudText,
        ));
}
