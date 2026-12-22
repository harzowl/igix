//! Per-frame camera motion, timing sample and debug HUD updates.

use bevy::ecs::system::SystemParam;
use bevy::input::ButtonInput;
use bevy::input::mouse::{
    AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollPixelsPerLine,
};
use bevy::prelude::{
    KeyCode, Local, Projection, Query, Res, ResMut, Single, Text, Time, Transform, Visibility, With,
};
use igix_render::{RenderPositionExt, ViewModelOffset, baseline_fov_y_radians};

use crate::camera::CameraInput;
use crate::gameplay::{RenderCamera, ViewerGameplay};
use crate::input_map::PlayerInputBindings;
use crate::runtime::{HudRoot, HudText, ViewerCamera, ViewerState};

/// Read-only frame input resources sampled for camera motion.
#[derive(SystemParam)]
pub(crate) struct MotionResources<'w> {
    /// Held keyboard keys.
    keys: Res<'w, ButtonInput<KeyCode>>,

    /// Accumulated relative mouse motion for the current frame.
    motion: Res<'w, AccumulatedMouseMotion>,

    /// Accumulated mouse wheel scroll for the current frame.
    scroll: Res<'w, AccumulatedMouseScroll>,

    /// Pixel-per-line conversion ratio for wheel events.
    scroll_ratio: Res<'w, MouseScrollPixelsPerLine>,

    /// Frame clock supplying the real delta.
    time: Res<'w, Time>,
}

/// Advances the camera with real frame delta and updates timing state.
pub(crate) fn update_viewer_motion(
    mut state: ResMut<ViewerState>,
    inputs: MotionResources<'_>,
    gameplay: Option<Res<ViewerGameplay>>,
    mut camera_transform_query: Single<&mut Transform, With<ViewerCamera>>,
    mut projection_query: Single<&mut Projection, With<ViewerCamera>>,
    mut view_model_offset: ResMut<ViewModelOffset>,
) {
    let _span = tracing::trace_span!("host_viewer_motion").entered();
    let delta_seconds = inputs.time.delta_secs();
    let baseline_fov = baseline_fov_y_radians();

    if let Some(gameplay) = gameplay.as_deref()
        && !gameplay.free_fly
    {
        let view = gameplay.render_camera();

        apply_gameplay_view(
            &view,
            &mut state,
            delta_seconds,
            &mut camera_transform_query,
            &mut projection_query,
            &mut view_model_offset,
            baseline_fov,
        );

        return;
    }

    let camera_input = if state.input.is_active() {
        sample_camera_input(&inputs, &state.input_bindings)
    } else {
        CameraInput::default()
    };

    state.camera.advance(camera_input, delta_seconds);
    state.timing.sample(delta_seconds);
    view_model_offset.lateral = 0.0;
    view_model_offset.vertical = 0.0;

    let transform = state
        .camera
        .position()
        .to_bevy_transform(state.camera.yaw(), state.camera.pitch());

    **camera_transform_query = transform;
    set_vertical_fov(&mut projection_query, baseline_fov);
}

/// Applies one gameplay-rendered camera pose, lens and view-model offset.
fn apply_gameplay_view(
    view: &RenderCamera,
    state: &mut ViewerState,
    delta_seconds: f32,
    camera_transform: &mut Single<&mut Transform, With<ViewerCamera>>,
    projection: &mut Single<&mut Projection, With<ViewerCamera>>,
    view_model_offset: &mut ViewModelOffset,
    baseline_fov: f32,
) {
    state.timing.sample(delta_seconds);
    state.camera.set_pose(view.position, view.yaw, view.pitch);
    ***camera_transform = view.transform;
    view_model_offset.lateral = view.view_model_lateral;
    view_model_offset.vertical = view.view_model_vertical;

    // Letterbox bars crop the rendered frame; they do not widen the lens.
    // Dividing by the viewport factor here widened the FOV to ~105 degrees
    // vertical at the authored 0.7 viewport instead of the retail 73.74.
    set_vertical_fov(projection, baseline_fov * view.fov_scale);
}

/// Applies one vertical field of view to the host perspective projection.
fn set_vertical_fov(projection: &mut Projection, fov_radians: f32) {
    if let Projection::Perspective(perspective) = projection {
        let clamped = fov_radians.clamp(0.01, std::f32::consts::PI - 0.01);

        if (perspective.fov - clamped).abs() > f32::EPSILON {
            perspective.fov = clamped;
        }
    }
}

/// Samples keys, relative mouse motion and wheel notches into one camera input.
fn sample_camera_input(
    inputs: &MotionResources<'_>,
    bindings: &PlayerInputBindings,
) -> CameraInput {
    let axes = bindings.camera_axes(&inputs.keys);
    let boost = inputs.keys.pressed(KeyCode::ShiftLeft) || inputs.keys.pressed(KeyCode::ShiftRight);
    let scroll = inputs.scroll.to_lines(&inputs.scroll_ratio);

    CameraInput {
        forward: axes.forward,
        right: axes.right,
        up: axes.up,
        boost,
        look_x: inputs.motion.delta.x,
        look_y: inputs.motion.delta.y,
        wheel_notches: scroll.delta.y,
    }
}

/// Minimum seconds between debug HUD text rebuilds.
const HUD_TEXT_REFRESH_SECONDS: f32 = 0.1;

/// Cached HUD text and elapsed refresh time preventing per-frame text layout.
#[derive(Default)]
pub(crate) struct HudTextCache {
    /// Last text uploaded to the HUD node, absent before the first upload.
    rendered: Option<String>,

    /// Seconds accumulated since the last refresh.
    elapsed: f32,
}

/// Updates HUD text content and root visibility from current runtime state.
pub(crate) fn update_hud(
    state: Res<ViewerState>,
    gameplay: Option<Res<ViewerGameplay>>,
    time: Option<Res<Time>>,
    mut cache: Local<HudTextCache>,
    mut text_query: Query<&mut Text, With<HudText>>,
    mut visibility_query: Query<&mut Visibility, With<HudRoot>>,
) {
    let _span = tracing::trace_span!("host_hud_update").entered();
    let visible = state.input.hud_visible();
    let visibility = if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    for mut node_visibility in &mut visibility_query {
        if *node_visibility != visibility {
            *node_visibility = visibility;
        }
    }

    if !visible {
        cache.rendered = None;
        cache.elapsed = 0.0;

        return;
    }

    let delta = time.as_deref().map_or(1.0, Time::delta_secs);

    if delta.is_finite() && delta > 0.0 {
        cache.elapsed += delta;
    }

    if cache.rendered.is_some() && cache.elapsed < HUD_TEXT_REFRESH_SECONDS {
        return;
    }

    cache.elapsed = 0.0;
    refresh_hud_text(&state, gameplay.as_deref(), &mut cache, &mut text_query);
}

/// Rebuilds and uploads HUD text only when its formatted content changed.
fn refresh_hud_text(
    state: &ViewerState,
    gameplay: Option<&ViewerGameplay>,
    cache: &mut HudTextCache,
    text_query: &mut Query<&mut Text, With<HudText>>,
) {
    let mut rendered = state.hud_text();

    if let Some(gameplay) = gameplay {
        rendered.push('\n');
        rendered.push_str(&gameplay.status);
    }

    if cache.rendered.as_deref() == Some(rendered.as_str()) {
        return;
    }

    for mut text in text_query.iter_mut() {
        if text.0 != rendered {
            text.0.clone_from(&rendered);
        }
    }

    cache.rendered = Some(rendered);
}
