//! Pause menu input, navigation and action helpers.

use super::*;

/// Opens or backs out of the pause menu in response to Esc.
pub(super) fn apply_escape(
    gameplay: &mut ViewerGameplay,
    state: &mut ViewerState,
    cursor: &mut CursorOptions,
) {
    if gameplay.pause.is_open() {
        if gameplay.pause.back() {
            resume_after_menu(gameplay, state);
        }
    } else if state.input.captured() {
        state.input.release_capture();
        gameplay.pause.open();
        gameplay.session.set_paused(true);
    }

    sync_pause_cursor(cursor, state);
}

/// Reports whether the active screen is a nested submenu.
pub(super) fn is_submenu(view: Option<PauseMenuView>) -> bool {
    matches!(view, Some(PauseMenuView::Sound | PauseMenuView::Controls))
}

impl PauseAction {
    /// Applies navigation keys and pointer activation to the open menu.
    pub(super) fn navigate_and_activate(
        gameplay: &mut ViewerGameplay,
        keys: &ButtonInput<KeyCode>,
        buttons: &ButtonInput<MouseButton>,
        rows: &Query<PauseRowCursorQuery>,
    ) -> Self {
        gameplay.pause.apply_keyboard_navigation(keys);

        let pointer_pressed = gameplay.pause.apply_pointer_rows(buttons, rows);
        let activate = keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::Space)
            || keys.just_pressed(KeyCode::NumpadEnter)
            || pointer_pressed;

        if !activate {
            return Self::None;
        }

        gameplay.pause.activate()
    }
}

/// Executes a menu command against the gameplay session and viewer state.
pub(super) fn apply_action(
    gameplay: &mut ViewerGameplay,
    state: &mut ViewerState,
    action: PauseAction,
    app_exit: &mut MessageWriter<AppExit>,
) {
    match action {
        PauseAction::None => {}
        PauseAction::Resume => resume_after_menu(gameplay, state),
        PauseAction::Restart => restart_after_menu(gameplay, state),
        PauseAction::Quit => {
            gameplay.session.set_paused(false);
            app_exit.write(AppExit::Success);
        }
    }
}

/// Reports whether a navigation key requests returning to the parent menu.
pub(super) fn back_key_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::Backspace)
}

/// Resumes gameplay and recaptures the pointer after the menu closes.
pub(super) fn resume_after_menu(gameplay: &mut ViewerGameplay, state: &mut ViewerState) {
    gameplay.free_fly = false;
    gameplay.session.set_paused(false);
    state.input.resume_capture();
    gameplay.refresh_status();
}

/// Restarts the mission through the existing retry path and resumes play.
pub(super) fn restart_after_menu(gameplay: &mut ViewerGameplay, state: &mut ViewerState) {
    gameplay.session.retry();
    gameplay.vehicles.restart();
    resume_after_menu(gameplay, state);
}

impl PauseMenuState {
    /// Applies vertical navigation keys to the active menu screen.
    fn apply_keyboard_navigation(&mut self, keys: &ButtonInput<KeyCode>) {
        let up = keys.just_pressed(KeyCode::ArrowUp)
            || keys.just_pressed(KeyCode::KeyW)
            || keys.just_pressed(KeyCode::Numpad8);
        let down = keys.just_pressed(KeyCode::ArrowDown)
            || keys.just_pressed(KeyCode::KeyS)
            || keys.just_pressed(KeyCode::Numpad2);

        if up {
            self.step(-1);
        }

        if down {
            self.step(1);
        }
    }

    /// Applies hover selection and pressed activation from UI row interactions.
    fn apply_pointer_rows(
        &mut self,
        buttons: &ButtonInput<MouseButton>,
        rows: &Query<PauseRowCursorQuery>,
    ) -> bool {
        let clicked = buttons.just_pressed(MouseButton::Left);

        for item in rows {
            if !item.cursor.cursor_over() {
                continue;
            }

            self.select(item.row.index);

            if clicked {
                return true;
            }
        }

        false
    }
}
