//! Window defaults and pointer capture options for the viewer.

use bevy::window::{CursorGrabMode, CursorOptions, PresentMode, Window};
use igix_settings::Settings;

/// Prefix before the mission path in the viewer window title.
const TITLE_PREFIX: &str = "IGIX - ";

/// Viewer window size, VSync and mission title settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowConfig {
    /// Initial window width in pixels.
    pub(crate) width: u32,

    /// Initial window height in pixels.
    pub(crate) height: u32,

    /// Whether vertical synchronization is enabled.
    pub(crate) vsync: bool,

    /// Title including the selected mission path.
    pub(crate) title: String,
}

impl WindowConfig {
    /// Builds the resizable window configuration from viewer settings.
    pub(crate) fn from_settings(settings: &Settings, mission: &str) -> Self {
        Self {
            width: settings.display.width,
            height: settings.display.height,
            vsync: settings.display.vsync,
            title: format!("{TITLE_PREFIX}{mission}"),
        }
    }

    /// Converts the configuration into a Bevy primary window description.
    pub(crate) fn to_bevy_window(&self) -> Window {
        Window {
            title: self.title.clone(),
            resolution: (self.width, self.height).into(),
            present_mode: if self.vsync {
                PresentMode::AutoVsync
            } else {
                PresentMode::AutoNoVsync
            },
            resizable: true,
            ..Window::default()
        }
    }
}

/// Synchronizes cursor visibility and grab mode with capture and cursor mode.
///
/// When a decoded retail pointer sprite is active the system cursor stays
/// hidden in every state and the host draws the software cursor only while
/// pointer capture is released.
pub(crate) fn sync_cursor(cursor: &mut CursorOptions, captured: bool, software_cursor: bool) {
    let visible = !captured && !software_cursor;
    let grab_mode = if captured {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };

    if cursor.visible == visible && cursor.grab_mode == grab_mode {
        return;
    }

    cursor.visible = visible;
    cursor.grab_mode = grab_mode;
}

/// Creates the cursor options applied while pointer capture is active.
pub(crate) fn captured_cursor_options() -> CursorOptions {
    CursorOptions {
        visible: false,
        grab_mode: CursorGrabMode::Locked,
        ..CursorOptions::default()
    }
}
