//! Bevy plugin, viewer resources and marker components.

mod input;
mod motion;
pub(crate) mod startup;

use crate::camera::FreeFlyCamera;
use crate::hud::{HudFrame, HudModel};
use crate::input::InputState;
use crate::timing::FrameTiming;
use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::embedded_asset;
use bevy::prelude::{Component, IntoScheduleConfigs, Resource};

/// Bevy plugin wiring startup, input, camera motion and HUD systems.
pub(crate) struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    /// Registers viewer systems in the startup and update schedules.
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fonts/alexandria.ttf");
        embedded_asset!(app, "fonts/arimo.ttf");
        embedded_asset!(app, "fonts/kelly_slab.ttf");

        app.add_systems(
            Startup,
            (startup::initialize_capture, startup::spawn_viewer_scene).chain(),
        );
        app.add_systems(
            Update,
            (
                input::handle_input_events,
                crate::pause::handle_pause_input,
                crate::gameplay::update_gameplay,
                crate::object_presentation::update_object_model_variants,
                crate::gameplay_hud::update_gameplay_hud,
                crate::pause_ui::update_pause_ui,
                crate::cursor::update_game_cursor,
                motion::update_viewer_motion,
                motion::update_hud,
            )
                .chain(),
        );
    }
}

/// Marker component for the single host-owned perspective camera.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ViewerCamera;

/// Marker component for the root debug HUD UI node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HudRoot;

/// Marker component for the debug HUD text entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HudText;

/// Mutable host runtime derived from validated viewer settings.
#[derive(Resource, Debug, Clone)]
pub(crate) struct ViewerState {
    /// Free-fly camera pose, speed and control tuning.
    pub(crate) camera: FreeFlyCamera,

    /// Pointer capture, focus, HUD visibility and quit state.
    pub(crate) input: InputState,

    /// Smoothed frame timing displayed in the HUD.
    pub(crate) timing: FrameTiming,

    /// Static load summary plus diagnostic status.
    pub(crate) hud: HudModel,

    /// Whether the scene provides the retail pointer sprite.
    software_cursor: bool,
}

impl ViewerState {
    /// Builds runtime state from prepared camera, HUD and cursor settings.
    pub(crate) fn new(
        camera: FreeFlyCamera,
        hud_visible: bool,
        hud: HudModel,
        software_cursor: bool,
    ) -> Self {
        Self {
            camera,
            input: InputState::new(hud_visible),
            timing: FrameTiming::new(),
            hud,
            software_cursor,
        }
    }

    /// Reports whether the retail pointer sprite replaces the system cursor.
    #[must_use]
    pub(crate) fn software_cursor_enabled(&self) -> bool {
        self.software_cursor
    }

    /// Reports whether the software cursor should be visible this frame.
    #[must_use]
    pub(crate) fn software_cursor_visible(&self) -> bool {
        self.software_cursor && !self.input.captured()
    }

    /// Builds the current camera, timing and capture values for HUD formatting.
    pub(crate) fn hud_frame(&self) -> HudFrame {
        HudFrame {
            position: self.camera.position(),
            yaw: self.camera.yaw(),
            pitch: self.camera.pitch(),
            speed: self.camera.current_speed(),
            frame_time_seconds: self.timing.frame_time_seconds(),
            fps: self.timing.frames_per_second(),
            captured: self.input.captured(),
        }
    }

    /// Formats the HUD text for the current runtime state.
    pub(crate) fn hud_text(&self) -> String {
        self.hud.format(&self.hud_frame())
    }
}
