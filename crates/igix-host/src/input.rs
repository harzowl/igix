//! Pointer-capture, focus and quit state transitions for the viewer.

/// State changes produced by one focus, click, key or close event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct InputActions {
    /// Whether the viewer should request a clean application exit.
    pub(crate) quit: bool,

    /// Whether held key, mouse and pointer motion state must be cleared.
    pub(crate) clear_held: bool,
}

impl InputActions {
    /// Combines another event result into this accumulator.
    pub(crate) fn merge(&mut self, other: Self) {
        self.quit |= other.quit;
        self.clear_held |= other.clear_held;
    }
}

/// Focus, capture, HUD visibility and quit state machine for the viewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputState {
    /// Whether the primary window currently has focus.
    focused: bool,

    /// Whether the pointer is captured for relative look motion.
    captured: bool,

    /// Whether the viewer has not yet performed its initial ready capture.
    startup_capture_pending: bool,

    /// Whether the F3 debug HUD is currently visible.
    hud_visible: bool,
}

impl InputState {
    /// Creates state with the configured initial HUD visibility.
    pub(crate) fn new(hud_visible: bool) -> Self {
        Self {
            focused: false,
            captured: false,
            startup_capture_pending: true,
            hud_visible,
        }
    }

    /// Applies the initial window focus observed when the viewer becomes ready.
    pub(crate) fn initialize(&mut self, focused: bool) -> InputActions {
        self.captured = false;
        self.startup_capture_pending = true;

        self.on_focus(focused)
    }

    /// Handles a window focus gain or loss.
    pub(crate) fn on_focus(&mut self, focused: bool) -> InputActions {
        let mut actions = InputActions::default();

        if focused {
            self.focused = true;

            if self.startup_capture_pending {
                self.startup_capture_pending = false;
                self.captured = true;
            }
        } else {
            if self.focused || self.captured {
                actions.clear_held = true;
            }

            self.focused = false;
            self.captured = false;
        }

        actions
    }

    /// Captures the pointer when the focused window is clicked.
    pub(crate) fn on_click(&mut self) {
        if self.focused {
            self.startup_capture_pending = false;
            self.captured = true;
        }
    }

    /// Releases the pointer capture without requesting quit.
    pub(crate) fn release_capture(&mut self) {
        if self.focused {
            self.startup_capture_pending = false;
            self.captured = false;
        }
    }

    /// Recaptures the pointer for active gameplay after a pause overlay closes.
    pub(crate) fn resume_capture(&mut self) {
        if self.focused {
            self.startup_capture_pending = false;
            self.captured = true;
        }
    }

    /// Releases capture on Esc, or requests quit when already released.
    pub(crate) fn on_escape(&mut self) -> InputActions {
        let mut actions = InputActions::default();

        if !self.focused {
            return actions;
        }

        if self.captured {
            self.release_capture();
        } else {
            actions.quit = true;
        }

        actions
    }

    /// Requests quit for Q only while capture is released.
    pub(crate) fn on_quit_key(&mut self) -> InputActions {
        let mut actions = InputActions::default();

        if self.focused && !self.captured {
            actions.quit = true;
        }

        actions
    }

    /// Toggles the debug HUD for F3 while the window is focused.
    pub(crate) fn on_toggle_hud(&mut self) {
        if self.focused {
            self.hud_visible = !self.hud_visible;
        }
    }

    /// Marks the session for clean exit on a window close request.
    pub(crate) fn on_window_close(&mut self) -> InputActions {
        InputActions {
            quit: true,
            clear_held: false,
        }
    }

    /// Returns whether keys and mouse motion may control the camera.
    pub(crate) fn is_active(&self) -> bool {
        self.focused && self.captured
    }

    /// Returns whether the primary window currently has focus.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn focused(&self) -> bool {
        self.focused
    }

    /// Returns whether the pointer is currently captured.
    #[must_use]
    pub(crate) fn captured(&self) -> bool {
        self.captured
    }

    /// Returns whether the debug HUD is visible.
    #[must_use]
    pub(crate) fn hud_visible(&self) -> bool {
        self.hud_visible
    }

    /// Returns whether captured gameplay input is currently active.
    #[must_use]
    pub(crate) fn input_active(&self) -> bool {
        self.is_active()
    }
}
