//! Bevy plugin, viewer resources and marker components.

mod input;
mod motion;
pub(crate) mod startup;

use crate::camera::FreeFlyCamera;
use crate::hud::{HudFrame, HudModel};
use crate::input::InputState;
use crate::input_map::PlayerInputBindings;
use crate::timing::FrameTiming;
use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::embedded_asset;
use bevy::prelude::{Component, IntoScheduleConfigs, Resource};
use bevy::ui_render::prelude::UiMaterialPlugin;

/// Bevy plugin wiring startup, input, camera motion and HUD systems.
pub(crate) struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    /// Registers viewer systems in the startup and update schedules.
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fonts/alexandria.ttf");
        embedded_asset!(app, "fonts/arimo.ttf");
        embedded_asset!(app, "fonts/kelly_slab.ttf");
        embedded_asset!(app, "shaders/cutscene_filter.wgsl");
        app.add_plugins(UiMaterialPlugin::<
            crate::cutscene_filter::CutsceneFilterMaterial,
        >::default());

        app.add_systems(
            Startup,
            (
                startup::initialize_capture,
                crate::audio::start_audio_output,
                startup::spawn_viewer_scene,
            )
                .chain(),
        );
        app.init_resource::<crate::combat_effects::CombatEffectVisuals>();
        app.init_resource::<crate::weather_effects::WeatherVisuals>();
        app.init_resource::<crate::audio::HostAudio>();
        app.init_resource::<crate::cutscene_filter::CutsceneFilterAnimation>();
        app.add_systems(
            Update,
            (
                input::handle_input_events,
                crate::pause::handle_pause_input,
                crate::gameplay::update_gameplay,
                crate::audio::update_gameplay_audio,
                crate::gameplay::sync_vehicle_overrides,
                crate::gameplay::sync_object_overrides,
                crate::effect_models::sync_effect_models,
                crate::cutscene_filter::update_cutscene_filter_material,
                crate::cutscene_overlay::update_cutscene_overlay,
                crate::cutscene_overlay::update_cutscene_band_label,
                crate::cutscene_overlay::update_cutscene_bitmap_labels,
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (
                crate::status_hud::update_status_hud,
                crate::status_screen_update::update_status_screen,
                crate::character_animation::update_character_animations,
                crate::object_presentation::update_object_model_variants,
                crate::object_presentation::update_breakable_objects,
                crate::view_model::update_player_view_model,
                crate::gameplay_hud::update_gameplay_hud,
                crate::pause_ui::update_pause_ui,
                motion::update_viewer_motion,
                crate::combat_effects::update_combat_effects,
                crate::weather_effects::update_weather_effects,
                motion::update_hud,
            )
                .chain()
                .after(crate::cutscene_overlay::update_cutscene_bitmap_labels),
        );
        crate::trace::add_frame_timer(app);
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

    /// Profile-authored gameplay and free-fly input bindings.
    pub(crate) input_bindings: PlayerInputBindings,

    /// Display gamma exponent applied to the host camera.
    pub(crate) display_gamma: f32,
}

impl ViewerState {
    /// Builds runtime state from prepared camera, HUD, input and display settings.
    pub(crate) fn new(
        camera: FreeFlyCamera,
        hud_visible: bool,
        hud: HudModel,
        input_bindings: PlayerInputBindings,
        display_gamma: f32,
    ) -> Self {
        Self {
            camera,
            input: InputState::new(hud_visible),
            timing: FrameTiming::new(),
            hud,
            input_bindings,
            display_gamma,
        }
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
