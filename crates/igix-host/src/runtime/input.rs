//! Bevy input adapter driving the pointer capture and quit state machine.

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonInput;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::math::Vec2;
use bevy::prelude::{KeyCode, MessageReader, MessageWriter, MouseButton, Res, ResMut, Single};
use bevy::window::{CursorOptions, WindowCloseRequested, WindowFocused};

use crate::gameplay::ViewerGameplay;
use crate::input::InputActions;
use crate::runtime::ViewerState;
use crate::window::sync_cursor;

/// Mutable input resources cleared when the window loses focus.
#[derive(SystemParam)]
pub(crate) struct InputResources<'w> {
    /// Held keyboard keys.
    keys: ResMut<'w, ButtonInput<KeyCode>>,

    /// Held mouse buttons.
    mouse_buttons: ResMut<'w, ButtonInput<MouseButton>>,

    /// Accumulated relative mouse motion for the current frame.
    motion: ResMut<'w, AccumulatedMouseMotion>,

    /// Accumulated mouse wheel scroll for the current frame.
    scroll: ResMut<'w, AccumulatedMouseScroll>,
}

/// Applies focus, click, key and close events to capture and quit state.
pub(crate) fn handle_input_events(
    mut state: ResMut<ViewerState>,
    gameplay: Option<Res<ViewerGameplay>>,
    mut inputs: InputResources<'_>,
    mut focus_events: MessageReader<WindowFocused>,
    mut close_events: MessageReader<WindowCloseRequested>,
    mut cursor: Single<&mut CursorOptions>,
    mut app_exit: MessageWriter<AppExit>,
) {
    let mut actions = InputActions::default();
    let gameplay = gameplay.as_deref();

    apply_focus_events(&mut state, &mut focus_events, &mut actions);
    apply_pointer_events(&mut state, gameplay, &inputs);
    apply_key_events(&mut state, gameplay, &inputs, &mut actions);

    for _ in close_events.read() {
        actions.merge(state.input.on_window_close());
    }

    if actions.clear_held {
        clear_held_inputs(&mut inputs);
    }

    sync_cursor(
        &mut cursor,
        state.input.captured(),
        state.software_cursor_enabled(),
    );

    if actions.quit {
        sync_cursor(&mut cursor, false, false);
        app_exit.write(AppExit::Success);
    }
}

/// Applies window focus changes to capture state.
fn apply_focus_events(
    state: &mut ViewerState,
    events: &mut MessageReader<WindowFocused>,
    actions: &mut InputActions,
) {
    for event in events.read() {
        actions.merge(state.input.on_focus(event.focused));
    }
}

/// Applies primary-click capture and F1 HUD toggles.
fn apply_pointer_events(
    state: &mut ViewerState,
    gameplay: Option<&ViewerGameplay>,
    inputs: &InputResources<'_>,
) {
    let menu_open = gameplay.is_some_and(|gameplay| gameplay.pause.is_open());

    if inputs.mouse_buttons.just_pressed(MouseButton::Left) && !menu_open {
        state.input.on_click();
    }

    if inputs.keys.just_pressed(KeyCode::F1) {
        state.input.on_toggle_hud();
    }
}

/// Applies Esc release/quit and Q released-only quit keys.
fn apply_key_events(
    state: &mut ViewerState,
    gameplay: Option<&ViewerGameplay>,
    inputs: &InputResources<'_>,
    actions: &mut InputActions,
) {
    let pause_controls = gameplay.is_some_and(|gameplay| {
        !gameplay.free_fly && (gameplay.pause.is_open() || state.input.captured())
    });

    if inputs.keys.just_pressed(KeyCode::Escape) && !pause_controls {
        actions.merge(state.input.on_escape());
    }

    if inputs.keys.just_pressed(KeyCode::KeyQ)
        && !gameplay.is_some_and(|gameplay| gameplay.pause.is_open())
    {
        actions.merge(state.input.on_quit_key());
    }
}

/// Clears held keys, buttons, motion and scroll after focus loss.
fn clear_held_inputs(inputs: &mut InputResources<'_>) {
    inputs.keys.reset_all();
    inputs.mouse_buttons.reset_all();
    inputs.motion.delta = Vec2::ZERO;
    inputs.scroll.delta = Vec2::ZERO;
}
