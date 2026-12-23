#![deny(unsafe_code)]

//! Generated IGIX viewer settings schema.
//!
//! Every viewer option is declared once through the shared `keel-tools`
//! schema. The derive supplies command-line options, environment aliases, TOML
//! loading, `--set` resolution, defaults, help text and the generated
//! configuration reference. The default surface is `igix.toml` plus `--set`;
//! dedicated flags and environment aliases are opted into per field.

use std::fmt;
use std::path::PathBuf;

use keel_tools::config::{SettingsSchema, SettingsValueEnum};

mod bindings;
mod explicit;
mod input;

pub use bindings::BindingList;
pub use explicit::ExplicitSettings;
use input::__SettingsSchemaActionInputsFile;
use input::__SettingsSchemaInputsFile;
pub use input::{ActionInputs, Inputs, WeaponCategories};
pub use keel_tools::config::{ConfigError, UiValue, clap};

/// Smallest positive speed or sensitivity value accepted for viewer controls.
const MIN_POSITIVE_VALUE: f32 = 0.0;

/// Smallest boost multiplier and wheel step factor accepted for viewer controls.
const MIN_MULTIPLIER: f32 = 1.0;

/// Largest accepted audio volume multiplier.
const MAX_AUDIO_VOLUME: f32 = 1.0;

/// Complete IGIX viewer settings.
///
/// The schema is loaded from `igix.toml` in the platform config directory when
/// present, or from an explicit `--config`/`IGIX_CONFIG` path. A dedicated
/// command-line option overrides `--set`, which overrides an environment
/// alias, which overrides the TOML file, which overrides compiled defaults.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
#[config(prefix = "IGIX", file = "igix.toml", title = "IGIX", app = "igix")]
pub struct Settings {
    /// Filesystem paths used by IGIX.
    #[config(section)]
    pub paths: Paths,

    /// Mission selection for the viewer session.
    #[config(section)]
    pub viewer: Viewer,

    /// Free-fly camera and input defaults owned by the viewer.
    #[config(section)]
    pub controls: Controls,

    /// Remappable viewer input bindings owned by IGIX.
    ///
    /// One key or mouse token can bind only one action; conflicts fail before
    /// window launch.
    #[config(section)]
    pub inputs: Inputs,

    /// Weapon fire, optics and Peek input bindings owned by IGIX.
    ///
    /// One key or mouse token can bind only one action; conflicts fail before
    /// window launch.
    #[config(section)]
    pub actions: ActionInputs,

    /// Debug HUD defaults owned by the viewer.
    #[config(section)]
    pub hud: Hud,

    /// Window presentation defaults owned by the viewer.
    #[config(section)]
    pub display: Display,

    /// Audio channel defaults owned by the viewer.
    #[config(section)]
    pub audio: Audio,

    /// Diagnostic output and tracing.
    #[config(section)]
    pub diagnostics: Diagnostics,
}

/// Filesystem paths used by IGIX.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Paths {
    /// Directory containing the retail `missions/`, `common/` and data folders.
    ///
    /// Required. There is no default or automatic discovery. The directory is
    /// read only; `IGI.exe` is not required or fingerprinted. Use `--game-dir`
    /// or `IGIX_GAME_DIR` to supply it directly.
    #[config(cli, env, secret, required)]
    pub game_dir: PathBuf,
}

/// Mission selection for the viewer session.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Viewer {
    /// Mission path relative to `<game-dir>/missions`.
    ///
    /// Defaults to `location0/level1`; pass `--mission` or `IGIX_MISSION` to
    /// select another mission. Absolute paths, backslashes, colons, empty
    /// segments and dot segments are rejected by viewer validation.
    #[config(
        cli,
        env,
        default = "location0/level1".to_string(),
        default_text = "location0/level1"
    )]
    pub mission: String,
}

/// Free-fly camera and input defaults owned by the viewer.
///
/// These values are provisional viewer defaults, not retail parity constants.
/// They can be tuned through TOML or `--set` and remain subject to playtest.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Controls {
    /// Base free-fly speed in metres per second.
    ///
    /// Must be finite and greater than zero. Shift applies the boost
    /// multiplier to this base speed.
    #[config(default = 10.0)]
    pub move_speed: f32,

    /// Multiplier applied to movement speed while Shift is held.
    ///
    /// Must be finite and at least one.
    #[config(default = 4.0)]
    pub boost_multiplier: f32,

    /// Vertical movement speed in metres per second.
    ///
    /// Must be finite and greater than zero. Space ascends and Left Ctrl
    /// descends along world up and down.
    #[config(default = 8.0)]
    pub vertical_speed: f32,

    /// Smallest base movement speed reachable with the mouse wheel.
    ///
    /// Must be finite, greater than zero and no greater than `max_speed`.
    #[config(default = 1.0)]
    pub min_speed: f32,

    /// Largest base movement speed reachable with the mouse wheel.
    ///
    /// Must be finite and at least `min_speed`.
    #[config(default = 200.0)]
    pub max_speed: f32,

    /// Multiplicative step applied per mouse-wheel notch.
    ///
    /// Must be finite and greater than one.
    #[config(default = 1.25)]
    pub wheel_step_factor: f32,

    /// Mouse-look sensitivity in radians per relative pointer pixel.
    ///
    /// Must be finite and greater than zero.
    #[config(default = 0.0022)]
    pub mouse_sensitivity: f32,

    /// Whether vertical mouse motion is inverted after profile seeding.
    ///
    /// Defaults to false when no profile script exists.
    #[config(default = false)]
    pub mouse_invert: bool,
}

/// Debug HUD defaults owned by the viewer.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Hud {
    /// Whether the debug HUD is visible when the viewer starts.
    ///
    /// Defaults to false. F3 toggles visibility at runtime.
    #[config(default = false)]
    pub visible: bool,
}

/// Window presentation defaults owned by the viewer.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Display {
    /// Initial window width in pixels.
    ///
    /// Must be greater than zero. The window remains resizable.
    #[config(default = 1280)]
    pub width: u32,

    /// Initial window height in pixels.
    ///
    /// Must be greater than zero. The window remains resizable.
    #[config(default = 720)]
    pub height: u32,

    /// Whether frame presentation waits for vertical synchronization.
    ///
    /// Defaults to true. Turning it off uses Bevy's unsynchronized present
    /// mode so tearing is possible.
    #[config(default = true)]
    pub vsync: bool,

    /// Display gamma exponent applied to the rendered scene.
    ///
    /// Values above one brighten midtones and values below one darken them.
    /// Must be finite and greater than zero.
    #[config(default = 1.0)]
    pub gamma: f32,
}

/// Audio channel defaults owned by the viewer.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Audio {
    /// Whether speech playback is enabled.
    #[config(default = true)]
    pub speech_enabled: bool,

    /// Speech volume multiplier in zero through one.
    #[config(default = 1.0)]
    pub speech_volume: f32,

    /// Whether music playback is enabled before mission scripts override it.
    #[config(default = true)]
    pub music_enabled: bool,

    /// Music volume multiplier in zero through one.
    #[config(default = 1.0)]
    pub music_volume: f32,

    /// Whether sound effects are enabled before mission scripts override them.
    #[config(default = true)]
    pub fx_enabled: bool,

    /// Sound-effect volume multiplier in zero through one.
    #[config(default = 1.0)]
    pub fx_volume: f32,

    /// Whether host audio output and Bevy audio initialization are disabled.
    ///
    /// Defaults to false. Passing `--mute-audio` keeps headless and automated
    /// runs silent by never constructing or starting `AudioPlugin`.
    #[config(cli, default = false)]
    pub mute_audio: bool,
}

/// Diagnostic output and tracing.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Diagnostics {
    /// Which trace event groups to record.
    ///
    /// `off` disables tracing, `all` records every IGIX span and frame, and
    /// `cpu`, `gpu` and `frame` select one group. A bare `--trace` means all.
    ///
    /// ```sh
    /// igix --trace all
    /// ```
    #[config(
        cli,
        env,
        value_enum,
        implicit = TraceTargets::All,
        default = TraceTargets::Off
    )]
    pub trace: TraceTargets,

    /// Where `--trace` writes the report; a missing parent directory is created.
    ///
    /// Defaults to a timestamped file under the platform data directory's
    /// `logs/traces/` folder.
    ///
    /// ```sh
    /// igix --trace-out trace.json
    /// ```
    #[config(
        cli,
        env,
        secret,
        default_text = "a timestamped file under the platform data directory's logs/traces/"
    )]
    pub trace_out: Option<PathBuf>,
}

/// Groups of trace events the trace layer may record.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, SettingsValueEnum)]
pub enum TraceTargets {
    /// Tracing is disabled.
    #[default]
    Off,

    /// Record every IGIX span and frame.
    All,

    /// Record CPU-side IGIX spans and frames.
    Cpu,

    /// Record only render-side IGIX spans and frames.
    Gpu,

    /// Record only frame durations.
    Frame,
}

impl TraceTargets {
    /// Reports whether tracing is enabled.
    #[must_use]
    pub fn enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Reports whether one tracing target belongs to the selected group.
    #[must_use]
    pub fn records_span(self, target: &str) -> bool {
        match self {
            Self::Off => false,
            Self::All => true,
            Self::Cpu => !target.starts_with("igix_render"),
            Self::Gpu => target.starts_with("igix_render"),
            Self::Frame => false,
        }
    }

    /// Reports whether frame-duration events are recorded.
    #[must_use]
    pub fn records_frame(self) -> bool {
        self.enabled()
    }
}

/// Validation failure for a viewer setting outside schema-level parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsValueError {
    /// Dotted setting path that failed validation.
    field: &'static str,

    /// Requirement the parsed value did not satisfy.
    reason: &'static str,
}

impl SettingsValueError {
    /// Creates a validation error for one dotted setting path.
    fn new(field: &'static str, reason: &'static str) -> Self {
        Self { field, reason }
    }

    /// Returns the dotted setting path that failed validation.
    #[must_use]
    pub fn field(&self) -> &'static str {
        self.field
    }

    /// Returns the requirement the parsed value did not satisfy.
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.reason
    }
}

impl fmt::Display for SettingsValueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid setting '{}': {}",
            self.field, self.reason
        )
    }
}

impl std::error::Error for SettingsValueError {}

impl Settings {
    /// Validates viewer-owned numeric bounds not expressible in schema metadata.
    ///
    /// Call after loading and before using the settings. The checks reject
    /// non-finite, zero, negative or inverted control and window values with
    /// the dotted setting path in the error.
    pub fn validate_viewer_values(&self) -> Result<(), SettingsValueError> {
        self.validate_control_values()?;
        self.validate_display_values()?;

        self.validate_audio_values()
    }

    /// Validates control speed, boost, wheel and sensitivity bounds.
    fn validate_control_values(&self) -> Result<(), SettingsValueError> {
        ensure_positive("controls.move_speed", self.controls.move_speed)?;
        ensure_at_least_one("controls.boost_multiplier", self.controls.boost_multiplier)?;
        ensure_positive("controls.vertical_speed", self.controls.vertical_speed)?;
        ensure_positive("controls.min_speed", self.controls.min_speed)?;

        if !self.controls.max_speed.is_finite() || self.controls.max_speed < self.controls.min_speed
        {
            return Err(SettingsValueError::new(
                "controls.max_speed",
                "must be finite and at least controls.min_speed",
            ));
        }

        if !self.controls.wheel_step_factor.is_finite()
            || self.controls.wheel_step_factor <= MIN_MULTIPLIER
        {
            return Err(SettingsValueError::new(
                "controls.wheel_step_factor",
                "must be finite and greater than 1",
            ));
        }

        ensure_positive(
            "controls.mouse_sensitivity",
            self.controls.mouse_sensitivity,
        )
    }

    /// Validates display size and gamma bounds.
    fn validate_display_values(&self) -> Result<(), SettingsValueError> {
        if self.display.width == 0 {
            return Err(SettingsValueError::new(
                "display.width",
                "must be greater than 0",
            ));
        }

        if self.display.height == 0 {
            return Err(SettingsValueError::new(
                "display.height",
                "must be greater than 0",
            ));
        }

        ensure_positive("display.gamma", self.display.gamma)
    }

    /// Validates audio channel volume bounds.
    fn validate_audio_values(&self) -> Result<(), SettingsValueError> {
        ensure_volume("audio.speech_volume", self.audio.speech_volume)?;
        ensure_volume("audio.music_volume", self.audio.music_volume)?;

        ensure_volume("audio.fx_volume", self.audio.fx_volume)
    }
}

/// Rejects a non-finite or non-positive floating setting.
fn ensure_positive(field: &'static str, value: f32) -> Result<(), SettingsValueError> {
    if !value.is_finite() || value <= MIN_POSITIVE_VALUE {
        return Err(SettingsValueError::new(
            field,
            "must be finite and greater than 0",
        ));
    }

    Ok(())
}

/// Rejects a non-finite or below-one floating setting.
fn ensure_at_least_one(field: &'static str, value: f32) -> Result<(), SettingsValueError> {
    if !value.is_finite() || value < MIN_MULTIPLIER {
        return Err(SettingsValueError::new(
            field,
            "must be finite and at least 1",
        ));
    }

    Ok(())
}

/// Rejects a non-finite or out-of-range audio volume.
fn ensure_volume(field: &'static str, value: f32) -> Result<(), SettingsValueError> {
    if !value.is_finite() || !(MIN_POSITIVE_VALUE..=MAX_AUDIO_VOLUME).contains(&value) {
        return Err(SettingsValueError::new(
            field,
            "must be finite and between 0 and 1",
        ));
    }

    Ok(())
}
