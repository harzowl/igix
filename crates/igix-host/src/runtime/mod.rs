//! Bevy plugin, viewer resources and marker components.

mod input;
mod motion;
pub(crate) mod startup;

use crate::camera::FreeFlyCamera;
use crate::gameplay::{CameraPerspective, CameraPose, GameplayCamera, ViewerMode};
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

    /// Gameplay player pose, camera perspective and movement state.
    pub(crate) gameplay: GameplayCamera,

    /// Active viewer mode, defaulting to gameplay.
    pub(crate) mode: ViewerMode,

    /// Active gameplay camera perspective.
    pub(crate) perspective: CameraPerspective,

    /// Whether the F3 debug overlay is shown.
    pub(crate) debug_visible: bool,

    /// Pointer capture, focus, HUD visibility and quit state.
    pub(crate) input: InputState,

    /// Smoothed frame timing displayed in the HUD.
    pub(crate) timing: FrameTiming,

    /// Static load summary plus diagnostic status.
    pub(crate) hud: HudModel,
}

impl ViewerState {
    /// Builds runtime state from prepared camera, HUD and visibility settings.
    pub(crate) fn new(camera: FreeFlyCamera, hud_visible: bool, hud: HudModel) -> Self {
        let gameplay = GameplayCamera::new(camera.position(), camera.yaw(), camera.pitch());

        Self {
            camera,
            gameplay,
            mode: ViewerMode::Gameplay,
            perspective: CameraPerspective::FirstPerson,
            debug_visible: false,
            input: InputState::new(hud_visible),
            timing: FrameTiming::new(),
            hud,
        }
    }

    /// Returns the active camera pose for the current mode and perspective.
    pub(crate) fn active_pose(&self) -> CameraPose {
        match self.mode {
            ViewerMode::FreeFly => CameraPose {
                position: self.camera.position(),
                yaw: self.camera.yaw(),
                pitch: self.camera.pitch(),
                speed: self.camera.current_speed(),
            },
            ViewerMode::Gameplay => self.gameplay.camera_pose(self.perspective),
        }
    }

    /// Toggles between gameplay and developer free-fly modes.
    pub(crate) fn toggle_free_fly(&mut self) {
        match self.mode {
            ViewerMode::Gameplay => {
                let pose = self.gameplay.camera_pose(CameraPerspective::FirstPerson);
                self.camera.set_pose(pose.position, pose.yaw, pose.pitch);
                self.mode = ViewerMode::FreeFly;
            }
            ViewerMode::FreeFly => {
                self.mode = ViewerMode::Gameplay;
            }
        }
    }

    /// Toggles the first-person and third-person gameplay perspective.
    pub(crate) fn toggle_perspective(&mut self) {
        self.perspective = match self.perspective {
            CameraPerspective::FirstPerson => CameraPerspective::ThirdPerson,
            CameraPerspective::ThirdPerson => CameraPerspective::FirstPerson,
        };
    }

    /// Toggles the debug overlay visibility.
    pub(crate) fn toggle_debug(&mut self) {
        self.debug_visible = !self.debug_visible;
    }

    /// Builds the current camera, timing and capture values for HUD formatting.
    pub(crate) fn hud_frame(&self) -> HudFrame {
        let pose = self.active_pose();

        HudFrame {
            mode: self.mode,
            view: self.perspective,
            pose,
            frame_time_seconds: self.timing.frame_time_seconds(),
            fps: self.timing.frames_per_second(),
            captured: self.input.captured(),
        }
    }

    /// Formats the debug HUD text for the current runtime state.
    pub(crate) fn debug_hud_text(&self) -> String {
        self.hud.format(&self.hud_frame())
    }

    /// Formats the gameplay HUD text for the current runtime state.
    pub(crate) fn gameplay_hud_text(&self) -> String {
        self.hud.format_gameplay(&self.hud_frame())
    }

    /// Formats the active HUD text for the current runtime state.
    pub(crate) fn hud_text(&self) -> String {
        if self.debug_visible {
            self.debug_hud_text()
        } else {
            self.gameplay_hud_text()
        }
    }
}
