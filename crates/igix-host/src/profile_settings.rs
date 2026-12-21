//! Viewer-setting seeds from one active gameplay profile.

use igix_gameplay::ActivePlayerProfile;
use igix_settings::{ExplicitSettings, Settings};

use crate::error::HostError;

/// Host conversion from the retail `GOInMouSens` scalar to radians per pixel.
///
/// The shipped 0.4 profile scalar maps to the viewer's established 0.0022
/// radians-per-pixel baseline; the conversion is engine-owned because the
/// script value is unitless and backend deltas are pointer pixels.
const PROFILE_MOUSE_SENSITIVITY_SCALE: f32 = 0.0055;

/// Smallest accepted profile scalar and audio volume.
const MIN_VOLUME: f32 = 0.0;

/// Largest accepted profile audio volume.
const MAX_VOLUME: f32 = 1.0;

/// Profile values that seed viewer settings when no explicit value exists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileStartupSettings {
    /// Authored display width in pixels from `GOGfxDisp`.
    display_width: i32,

    /// Authored display height in pixels from `GOGfxDisp`.
    display_height: i32,

    /// Authored display gamma from `GOGfxGamma`.
    gamma: f32,

    /// Unitless mouse sensitivity scalar from `GOInMouSens`.
    mouse_sensitivity: f32,

    /// Authored mouse inversion flag from `GOInMouInv`.
    mouse_invert: i32,

    /// Whether speech playback is enabled.
    speech_enabled: bool,

    /// Authored speech volume.
    speech_volume: f32,

    /// Whether music playback is enabled.
    music_enabled: bool,

    /// Authored music volume.
    music_volume: f32,

    /// Whether sound effects are enabled.
    fx_enabled: bool,

    /// Authored sound-effect volume.
    fx_volume: f32,
}

impl ProfileStartupSettings {
    /// Applies profile values where the viewer setting was not explicitly supplied.
    pub fn apply_to(
        &self,
        settings: &mut Settings,
        explicit: &ExplicitSettings,
    ) -> Result<(), HostError> {
        self.apply_display(settings, explicit)?;
        self.apply_controls(settings, explicit)?;

        self.apply_audio(settings, explicit)
    }

    /// Seeds display width, height and gamma from profile data.
    fn apply_display(
        &self,
        settings: &mut Settings,
        explicit: &ExplicitSettings,
    ) -> Result<(), HostError> {
        if !explicit.contains("display.width") {
            settings.display.width = positive_dimension("display.width", self.display_width)?;
        }

        if !explicit.contains("display.height") {
            settings.display.height = positive_dimension("display.height", self.display_height)?;
        }

        if !explicit.contains("display.gamma") {
            settings.display.gamma = positive_scalar("display.gamma", self.gamma)?;
        }

        Ok(())
    }

    /// Seeds mouse inversion and sensitivity from profile data.
    fn apply_controls(
        &self,
        settings: &mut Settings,
        explicit: &ExplicitSettings,
    ) -> Result<(), HostError> {
        if !explicit.contains("controls.mouse_invert") {
            settings.controls.mouse_invert = self.mouse_invert != 0;
        }

        if !explicit.contains("controls.mouse_sensitivity") {
            let scalar = positive_scalar("controls.mouse_sensitivity", self.mouse_sensitivity)?;

            settings.controls.mouse_sensitivity = scalar * PROFILE_MOUSE_SENSITIVITY_SCALE;
        }

        Ok(())
    }

    /// Seeds speech, music and sound-effect channels from profile data.
    fn apply_audio(
        &self,
        settings: &mut Settings,
        explicit: &ExplicitSettings,
    ) -> Result<(), HostError> {
        if !explicit.contains("audio.speech_enabled") {
            settings.audio.speech_enabled = self.speech_enabled;
        }

        if !explicit.contains("audio.speech_volume") {
            settings.audio.speech_volume = unit_volume("audio.speech_volume", self.speech_volume)?;
        }

        if !explicit.contains("audio.music_enabled") {
            settings.audio.music_enabled = self.music_enabled;
        }

        if !explicit.contains("audio.music_volume") {
            settings.audio.music_volume = unit_volume("audio.music_volume", self.music_volume)?;
        }

        if !explicit.contains("audio.fx_enabled") {
            settings.audio.fx_enabled = self.fx_enabled;
        }

        if !explicit.contains("audio.fx_volume") {
            settings.audio.fx_volume = unit_volume("audio.fx_volume", self.fx_volume)?;
        }

        Ok(())
    }
}

impl From<&ActivePlayerProfile> for ProfileStartupSettings {
    /// Copies authored profile option values into a settings-seed owner.
    fn from(profile: &ActivePlayerProfile) -> Self {
        let core = &profile.profile.player_core;
        let display = &profile.profile.player_display;
        let mouse = &profile.profile.player_mouse;
        let speech = &profile.profile.player_speech;
        let music = &profile.profile.player_music;
        let fx = &profile.profile.player_fx;

        Self {
            display_width: display.display_width,
            display_height: display.display_height,
            gamma: core.gamma,
            mouse_sensitivity: mouse.mouse_sensitivity,
            mouse_invert: mouse.mouse_invert,
            speech_enabled: speech.speech_enabled,
            speech_volume: speech.speech_volume,
            music_enabled: music.music_enabled,
            music_volume: music.music_volume,
            fx_enabled: fx.fx_enabled,
            fx_volume: fx.fx_volume,
        }
    }
}

/// Converts one authored integer dimension into a positive window dimension.
fn positive_dimension(field: &'static str, value: i32) -> Result<u32, HostError> {
    let dimension = u32::try_from(value).ok().filter(|value| *value > 0);

    dimension.ok_or_else(|| invalid_profile_value(field, "must be a positive integer"))
}

/// Validates one finite positive authored scalar.
fn positive_scalar(field: &'static str, value: f32) -> Result<f32, HostError> {
    if !value.is_finite() || value <= MIN_VOLUME {
        return Err(invalid_profile_value(field, "must be finite and positive"));
    }

    Ok(value)
}

/// Validates one finite authored volume in zero through one.
fn unit_volume(field: &'static str, value: f32) -> Result<f32, HostError> {
    if !value.is_finite() || !(MIN_VOLUME..=MAX_VOLUME).contains(&value) {
        return Err(invalid_profile_value(
            field,
            "must be finite and between 0 and 1",
        ));
    }

    Ok(value)
}

/// Builds one settings-stage diagnostic for an invalid profile value.
fn invalid_profile_value(field: &'static str, reason: &'static str) -> HostError {
    HostError::settings(field, reason)
}
