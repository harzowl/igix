//! Per-frame camera motion, timing sample and debug HUD updates.

use bevy::ecs::system::SystemParam;
use bevy::input::ButtonInput;
use bevy::input::mouse::{
    AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollPixelsPerLine,
};
use bevy::prelude::{
    KeyCode, Local, Query, Res, ResMut, Single, Text, Time, Transform, Visibility, With,
};
use igix_core::RenderPosition;
use igix_render::camera_transform;

use crate::camera::CameraInput;
use crate::gameplay::ViewerGameplay;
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
) {
    let _span = tracing::trace_span!("host_viewer_motion").entered();
    let delta_seconds = inputs.time.delta_secs();

    if let Some(gameplay) = gameplay.as_deref()
        && !gameplay.free_fly
    {
        state.timing.sample(delta_seconds);

        let pose = gameplay.render_camera_pose();
        let position = RenderPosition {
            x: pose.position.x as f32,
            y: pose.position.y as f32,
            z: pose.position.z as f32,
        };
        let yaw = (pose.direction.x as f32).atan2(pose.direction.z as f32);
        let pitch = (pose.direction.y as f32).clamp(-1.0, 1.0).asin();

        state.camera.set_pose(position, yaw, pitch);
        **camera_transform_query = camera_transform(position, yaw, pitch);

        return;
    }

    let camera_input = if state.input.is_active() {
        sample_camera_input(&inputs)
    } else {
        CameraInput::default()
    };

    state.camera.advance(camera_input, delta_seconds);
    state.timing.sample(delta_seconds);

    let transform = camera_transform(
        state.camera.position(),
        state.camera.yaw(),
        state.camera.pitch(),
    );

    **camera_transform_query = transform;
}

/// Samples keys, relative mouse motion and wheel notches into one camera input.
fn sample_camera_input(inputs: &MotionResources<'_>) -> CameraInput {
    let keys = &inputs.keys;
    let forward = pressed_axis(keys.pressed(KeyCode::KeyW), keys.pressed(KeyCode::KeyS));
    let right = pressed_axis(keys.pressed(KeyCode::KeyD), keys.pressed(KeyCode::KeyA));
    let up = pressed_axis(
        keys.pressed(KeyCode::Space),
        keys.pressed(KeyCode::ControlLeft),
    );
    let boost = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let scroll = inputs.scroll.to_lines(&inputs.scroll_ratio);

    CameraInput {
        forward,
        right,
        up,
        boost,
        look_x: inputs.motion.delta.x,
        look_y: inputs.motion.delta.y,
        wheel_notches: scroll.delta.y,
    }
}

/// Converts a positive and negative key pair into a signed movement axis.
fn pressed_axis(positive: bool, negative: bool) -> f32 {
    let value = i8::from(positive) - i8::from(negative);

    f32::from(value)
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
