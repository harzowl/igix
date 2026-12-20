//! Prepared viewer session that owns loading outputs until host launch.

use bevy::app::{App, AppExit, PluginGroup};
use bevy::prelude::DefaultPlugins;
use bevy::window::WindowPlugin;
use igix_core::{DiagnosticStage, MissionPath};
use igix_gameplay::GameplaySession;
use igix_gameplay::player::{CollisionBox, WorldVector};
use igix_render::{RenderSceneData, StaticRenderPlugin};
use igix_settings::Settings;
use igix_world::WorldScene;

use crate::camera::FreeFlyCamera;
use crate::error::HostError;
use crate::gameplay::ViewerGameplay;
use crate::hud::HudModel;
use crate::runtime::{ViewerPlugin, ViewerState};
use crate::window::{WindowConfig, captured_cursor_options};

/// Validated settings, loaded scene and runtime state ready to open a window.
///
/// Preparing a session performs all validation and CPU setup before any Bevy
/// window exists. Calling [`ViewerSession::launch`] then opens the configured
/// resizable window and displays the already-loaded world and HUD.
#[derive(Debug)]
pub struct ViewerSession {
    /// Mutable camera, input, timing and HUD runtime state.
    state: ViewerState,

    /// Prebuilt renderer resource consumed by `StaticRenderPlugin` startup.
    render_scene: RenderSceneData,

    /// Window title, size and VSync defaults from settings.
    window_config: WindowConfig,

    /// Optional integrated gameplay session resource.
    gameplay: Option<ViewerGameplay>,
}

impl ViewerSession {
    /// Validates settings and builds all runtime state before window startup.
    ///
    /// Settings and mission validation run before any camera, HUD or window
    /// object is constructed. Render scene planning has already completed in
    /// the caller, so the returned session is ready for [`Self::launch`].
    pub fn prepare(
        settings: Settings,
        world: &WorldScene,
        render_scene: RenderSceneData,
    ) -> Result<Self, HostError> {
        Self::prepare_with_gameplay(settings, world, render_scene, None)
    }

    /// Prepare a session with an optional integrated gameplay session.
    pub fn prepare_with_gameplay(
        settings: Settings,
        world: &WorldScene,
        render_scene: RenderSceneData,
        gameplay: Option<GameplaySession>,
    ) -> Result<Self, HostError> {
        validate_settings(&settings)?;

        let mission = MissionPath::parse(&settings.viewer.mission).map_err(|error| {
            HostError::new(
                DiagnosticStage::Settings,
                "viewer.mission",
                error.to_string(),
            )
        })?;
        let window_config = WindowConfig::from_settings(&settings, mission.as_str());
        let camera = FreeFlyCamera::new(
            world.spawn.render_position,
            world.spawn.camera_yaw,
            world.spawn.camera_pitch,
            &settings.controls,
        );
        let hud = HudModel::new(mission.as_str(), &world.stats, &render_scene.stats());
        let state = ViewerState::new(camera, settings.hud.visible, hud);

        let boxes = world_collision_boxes(world);
        let gameplay = gameplay.map(|session| ViewerGameplay::new(session, boxes));

        Ok(Self {
            state,
            render_scene,
            window_config,
            gameplay,
        })
    }

    /// Returns the initial HUD text with spawn camera pose and zero timing.
    #[must_use]
    pub fn initial_hud_text(&self) -> String {
        self.state.hud_text()
    }

    /// Launches the Bevy window and runs the viewer until clean exit.
    pub fn launch(self) -> Result<(), HostError> {
        let window = self.window_config.to_bevy_window();
        let mut app = App::new();

        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            primary_cursor_options: Some(captured_cursor_options()),
            ..WindowPlugin::default()
        }));
        app.insert_resource(self.render_scene);
        app.insert_resource(self.state);

        if let Some(gameplay) = self.gameplay {
            app.insert_resource(gameplay);
        }

        app.add_plugins((StaticRenderPlugin, ViewerPlugin));

        let exit = app.run();

        match exit {
            AppExit::Success => Ok(()),
            AppExit::Error(code) => Err(HostError::new(
                DiagnosticStage::Viewer,
                "window",
                format!("viewer exited with error code {}", code.get()),
            )),
        }
    }

    /// Returns the window defaults used by this prepared session.
    #[cfg(test)]
    pub(crate) fn window_config(&self) -> &WindowConfig {
        &self.window_config
    }

    /// Returns the mutable host runtime state for mode and HUD checks.
    #[cfg(test)]
    pub(crate) fn state(&self) -> &ViewerState {
        &self.state
    }
}

/// Builds stage collision boxes from render-local model placement bounds.
fn world_collision_boxes(world: &WorldScene) -> Vec<CollisionBox> {
    world
        .placements
        .iter()
        .map(|placement| CollisionBox {
            min: WorldVector::new(
                f64::from(placement.render_bounds.min.x),
                f64::from(placement.render_bounds.min.y),
                f64::from(placement.render_bounds.min.z),
            ),
            max: WorldVector::new(
                f64::from(placement.render_bounds.max.x),
                f64::from(placement.render_bounds.max.y),
                f64::from(placement.render_bounds.max.z),
            ),
        })
        .collect()
}

/// Validates viewer-owned numeric setting bounds before building state.
fn validate_settings(settings: &Settings) -> Result<(), HostError> {
    settings.validate_viewer_values().map_err(|error| {
        HostError::new(DiagnosticStage::Settings, error.field(), error.reason())
    })?;

    Ok(())
}
