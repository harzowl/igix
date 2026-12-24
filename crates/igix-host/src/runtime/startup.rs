//! Startup systems that initialize capture and spawn the camera and HUD.

use bevy::asset::AssetServer;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, CompositingSpace};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::query::QueryData;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::prelude::Assets;
use bevy::prelude::{
    Camera, Camera3d, Commands, Entity, Handle, Node, Res, ResMut, Single, Text, TextColor,
    TextFont, TextShadow, Transform, UiRect, UiTargetCamera, Visibility, With, px,
};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::text::{Font, FontSize, FontSource};
use bevy::window::{CursorOptions, PrimaryWindow, Window};
use igix_render::{
    RenderPositionExt, RenderSceneData, VIEW_MODEL_RENDER_LAYER, ViewModelCamera,
    baseline_projection,
};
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

/// Neutral display gamma that leaves the scene ungraded.
const NEUTRAL_DISPLAY_GAMMA: f32 = 1.0;

/// Smallest positive display gamma accepted by camera grading.
const MIN_DISPLAY_GAMMA: f32 = 0.0;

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
    let mut overlays = ViewerOverlayContext {
        state: &state,
        scene: &scene,
        asset_server: &asset_server,
        images: &mut images,
        filter_materials: &mut filter_materials,
        display_height,
    };

    spawn_viewer_overlays(&mut commands, camera, &mut overlays);
    crate::cursor::install_system_cursor(&mut commands, window_entity, &scene, &mut images);
}

/// Viewer resources and display metrics shared by overlay spawn helpers.
struct ViewerOverlayContext<'a> {
    /// Current viewer runtime state.
    state: &'a ViewerState,

    /// Render scene data used to populate overlay content.
    scene: &'a RenderSceneData,

    /// Asset server used to load HUD fonts.
    asset_server: &'a AssetServer,

    /// Image assets receiving generated HUD textures.
    images: &'a mut Assets<Image>,

    /// Material assets receiving cutscene filter materials.
    filter_materials: &'a mut Assets<CutsceneFilterMaterial>,

    /// Physical display height in pixels.
    display_height: u32,
}

/// Loaded font handles shared by viewer overlay spawn functions.
struct ViewerFonts {
    /// English primary font handle.
    english_primary: Handle<Font>,

    /// Other-language primary font handle.
    other_language_primary: Handle<Font>,

    /// Secondary overlay font handle.
    secondary: Handle<Font>,
}

/// Loads viewer fonts and spawns gameplay, cutscene, status and pause overlays.
fn spawn_viewer_overlays(
    commands: &mut Commands,
    camera: Entity,
    context: &mut ViewerOverlayContext<'_>,
) {
    let fonts = ViewerFonts {
        english_primary: context.asset_server.load::<Font>(HUD_ALEXANDRIA_FONT_ASSET),
        other_language_primary: context.asset_server.load::<Font>(HUD_KELLY_SLAB_FONT_ASSET),
        secondary: context.asset_server.load::<Font>(HUD_ARIMO_FONT_ASSET),
    };

    spawn_viewer_effect_overlays(commands, camera, context, &fonts);
    spawn_viewer_text_overlays(commands, camera, context.state, &fonts);
}

/// Spawns gameplay, cutscene and status overlays around the viewer camera.
fn spawn_viewer_effect_overlays(
    commands: &mut Commands,
    camera: Entity,
    context: &mut ViewerOverlayContext<'_>,
    fonts: &ViewerFonts,
) {
    let gameplay_font = FontSource::list([
        FontSource::Handle(fonts.english_primary.clone()),
        FontSource::Handle(fonts.other_language_primary.clone()),
        FontSource::Handle(fonts.secondary.clone()),
    ]);
    let overlay_font = FontSource::Handle(fonts.secondary.clone());

    crate::gameplay_hud::spawn_gameplay_hud(
        commands,
        camera,
        context.scene,
        context.images,
        gameplay_font.clone(),
    );
    crate::cutscene_overlay::spawn_cutscene_overlay(
        commands,
        camera,
        context.scene,
        context.filter_materials,
        context.images,
        context.display_height,
        overlay_font,
    );
    crate::status_hud::spawn_status_hud(
        commands,
        camera,
        context.scene,
        context.images,
        gameplay_font,
    );
}

/// Spawns the pause menu and debug HUD using the loaded viewer font handles.
fn spawn_viewer_text_overlays(
    commands: &mut Commands,
    camera: Entity,
    state: &ViewerState,
    fonts: &ViewerFonts,
) {
    crate::pause_ui::spawn_pause_menu(
        commands,
        camera,
        fonts.english_primary.clone(),
        fonts.secondary.clone(),
    );
    spawn_hud(
        commands,
        camera,
        state,
        fonts.english_primary.clone(),
        fonts.other_language_primary.clone(),
        fonts.secondary.clone(),
    );
}

/// Spawns the host-owned perspective camera with the legacy render setup.
fn spawn_camera(commands: &mut Commands, state: &ViewerState, scene: &RenderSceneData) -> Entity {
    let transform = state
        .camera
        .position()
        .to_bevy_transform(state.camera.yaw(), state.camera.pitch());
    let clear = clear_colour(scene.clear_colour());
    let camera = Camera {
        clear_color: ClearColorConfig::Custom(clear),
        ..Camera::default()
    };
    let grading = gamma_grading(state.display_gamma);
    let tonemapping = if grading.is_some() {
        Tonemapping::Linear
    } else {
        Tonemapping::None
    };
    let camera_entity = {
        let mut entity = commands.spawn((
            Camera3d::default(),
            camera,
            CompositingSpace::Srgb,
            baseline_projection(),
            tonemapping,
            DebandDither::Disabled,
            transform,
            ViewerCamera,
        ));

        if let Some(grading) = grading.clone() {
            entity.insert(grading);
        }

        entity.id()
    };

    spawn_view_model_camera(commands, transform, tonemapping, grading);

    camera_entity
}

/// Spawns the overlay camera that renders first-person view-model batches on top of world effects.
fn spawn_view_model_camera(
    commands: &mut Commands,
    transform: Transform,
    tonemapping: Tonemapping,
    grading: Option<ColorGrading>,
) {
    let mut entity = commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..Camera::default()
        },
        CompositingSpace::Srgb,
        baseline_projection(),
        tonemapping,
        DebandDither::Disabled,
        transform,
        RenderLayers::layer(VIEW_MODEL_RENDER_LAYER),
        ViewModelCamera,
    ));

    if let Some(grading) = grading {
        entity.insert(grading);
    }
}

/// Builds camera color grading for a non-neutral display gamma.
pub(crate) fn gamma_grading(gamma: f32) -> Option<ColorGrading> {
    if !gamma.is_finite()
        || gamma <= MIN_DISPLAY_GAMMA
        || (gamma - NEUTRAL_DISPLAY_GAMMA).abs() <= f32::EPSILON
    {
        return None;
    }

    let section = ColorGradingSection {
        gamma,
        ..ColorGradingSection::default()
    };

    Some(ColorGrading {
        global: ColorGradingGlobal::default(),
        shadows: section,
        midtones: section,
        highlights: section,
    })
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
