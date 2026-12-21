//! Pointer capture, focus and quit state tests.

use crate::input::InputState;

#[test]
fn debug_hud_starts_hidden_by_default_and_toggles_when_focused() {
    let mut state = InputState::new(false);

    assert!(!state.hud_visible());
    state.initialize(true);
    state.on_toggle_hud();

    assert!(state.hud_visible());

    state.on_toggle_hud();

    assert!(!state.hud_visible());
}

#[test]
fn ready_focused_viewer_captures_pointer_and_toggles_hud() {
    let mut state = InputState::new(true);

    assert!(!state.is_active());

    let actions = state.initialize(true);

    assert!(!actions.quit);
    assert!(!actions.clear_held);
    assert!(state.focused());
    assert!(state.captured());
    assert!(state.is_active());
    assert!(state.hud_visible());

    state.on_toggle_hud();

    assert!(!state.hud_visible());

    state.on_toggle_hud();

    assert!(state.hud_visible());
}

#[test]
fn escape_releases_capture_then_quits_and_q_quits_only_released() {
    let mut state = InputState::new(true);

    state.initialize(true);

    let first = state.on_escape();

    assert!(!first.quit);
    assert!(!state.captured());

    let second = state.on_escape();

    assert!(second.quit);

    state.initialize(true);
    assert!(state.captured());
    assert!(!state.on_quit_key().quit);

    let release = state.on_escape();

    assert!(!release.quit);
    assert!(state.on_quit_key().quit);
}

#[test]
fn pause_releases_then_resumes_pointer_capture() {
    let mut state = InputState::new(true);

    state.initialize(true);
    state.release_capture();
    assert!(!state.captured());
    assert!(!state.is_active());

    state.resume_capture();
    assert!(state.captured());
    assert!(state.is_active());
}

#[test]
fn focus_loss_releases_capture_clears_held_input_and_requires_click() {
    let mut state = InputState::new(true);

    state.initialize(true);

    let lost = state.on_focus(false);

    assert!(lost.clear_held);
    assert!(!lost.quit);
    assert!(!state.focused());
    assert!(!state.captured());
    assert!(!state.is_active());

    state.on_click();
    assert!(!state.captured());

    let regained = state.on_focus(true);

    assert!(!regained.clear_held);
    assert!(state.focused());
    assert!(!state.captured());

    state.on_click();
    assert!(state.captured());

    let released = state.on_escape();

    assert!(!released.quit);

    state.on_click();
    assert!(state.captured());

    let closed = state.on_window_close();

    assert!(closed.quit);
}

#[test]
fn unfocused_viewer_ignores_keys_and_initial_ready_captures_on_focus() {
    let mut state = InputState::new(false);

    let ready = state.initialize(false);

    assert!(!ready.clear_held);
    assert!(!state.focused());
    assert!(!state.captured());

    state.on_toggle_hud();
    assert!(!state.hud_visible());
    assert!(!state.on_escape().quit);
    assert!(!state.on_quit_key().quit);

    let focused = state.on_focus(true);

    assert!(!focused.quit);
    assert!(state.captured());
    assert!(state.is_active());
}
