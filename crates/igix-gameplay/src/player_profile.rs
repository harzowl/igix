//! Active player-profile loading, locale selection and profile-owned options.

use std::fs;

use igix_assets::DataRoot;
use igix_mission::MissionManifest;

use crate::definitions::{PlayerProfile, PlayerProfileCatalog, load_player_profiles};
use crate::error::{GameplayError, GameplayErrorKind};

/// Root configuration script path relative to the data root.
const ROOT_CONFIG_PATH: &str = "config.qvm";

/// Language token whose mission scripts report the USA locale branch.
const USA_LANGUAGE_TOKEN: &str = "ENGLISH";

/// One resolved active player profile with its content-control state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActivePlayerProfile {
    /// Effective profile from the selected root or locale configuration script.
    pub profile: PlayerProfile,

    /// Content-control password authored by `GOContentControlPW`.
    pub content_control_password: String,

    /// Logical script path that supplied the active profile, or `None` for defaults.
    pub source_path: Option<String>,
}

impl ActivePlayerProfile {
    /// Loads the active profile from `config.qvm` and its matching locale script.
    ///
    /// The root script supplies the language token used to select
    /// `language/<locale>/config.qvm`. A matching locale script overrides the
    /// root profile; the root script remains the fallback when the locale script
    /// is absent. Missing configuration files resolve to the compiled defaults.
    pub fn load(root: &DataRoot) -> Result<Self, GameplayError> {
        let root_catalog = optional_catalog(root, ROOT_CONFIG_PATH)?;
        let root_profile = root_catalog
            .as_ref()
            .and_then(selected_profile)
            .unwrap_or_default();
        let root_password = root_catalog
            .as_ref()
            .map(|catalog| catalog.content_control_password.clone())
            .unwrap_or_default();
        let locale_path = locale_config_path(&root_profile.player_core.language)?;

        if let Some(path) = locale_path.filter(|path| has_script(root, path))
            && let Some(profile) = locale_profile(root, &path, &root_password)?
        {
            return Ok(profile);
        }

        if root_catalog.is_some() {
            return Ok(Self {
                profile: root_profile,
                content_control_password: root_password,
                source_path: Some(ROOT_CONFIG_PATH.to_owned()),
            });
        }

        Ok(Self::default())
    }

    /// Returns the authored profile player name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.profile.player_core.name
    }

    /// Returns whether a non-empty content-control password locks gore options.
    #[must_use]
    pub fn content_control_locked(&self) -> bool {
        !self.content_control_password.is_empty()
    }

    /// Returns whether the active language selects the USA mission-flow branch.
    #[must_use]
    pub fn country_usa(&self) -> bool {
        self.profile
            .player_core
            .language
            .trim()
            .eq_ignore_ascii_case(USA_LANGUAGE_TOKEN)
    }

    /// Builds the initial audio settings described by this profile.
    #[must_use]
    pub fn audio_settings(&self) -> GameplayAudioSettings {
        GameplayAudioSettings::from_profile(&self.profile)
    }

    /// Resolves the mission path selected by `GOActiveMission`, if present.
    pub fn startup_mission_path(&self, root: &DataRoot) -> Result<Option<String>, GameplayError> {
        let mission_id = self.profile.player_core.active_mission;

        if mission_id < 0 {
            return Ok(None);
        }

        self.mission_path_for_id(root, mission_id)
    }

    /// Resolves one mission id to its relative mission path.
    pub fn mission_path_for_id(
        &self,
        root: &DataRoot,
        target_id: i32,
    ) -> Result<Option<String>, GameplayError> {
        find_mission_path(root, target_id)
    }
}

/// Audio channel toggles and volumes applied before mission scripts run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameplayAudioSettings {
    /// Whether speech playback is enabled.
    pub speech_enabled: bool,

    /// Speech volume multiplier in zero through one.
    pub speech_volume: f32,

    /// Whether music playback starts enabled.
    pub music_enabled: bool,

    /// Music volume multiplier in zero through one.
    pub music_volume: f32,

    /// Whether sound effects start enabled.
    pub fx_enabled: bool,

    /// Sound-effect volume multiplier in zero through one.
    pub fx_volume: f32,
}

impl GameplayAudioSettings {
    /// Builds audio settings from one loaded player profile.
    #[must_use]
    pub fn from_profile(profile: &PlayerProfile) -> Self {
        Self {
            speech_enabled: profile.player_speech.speech_enabled,
            speech_volume: profile.player_speech.speech_volume,
            music_enabled: profile.player_music.music_enabled,
            music_volume: profile.player_music.music_volume,
            fx_enabled: profile.player_fx.fx_enabled,
            fx_volume: profile.player_fx.fx_volume,
        }
    }

    /// Validates finite zero-through-one volume values.
    pub fn validate(&self, logical_path: &str) -> Result<(), GameplayError> {
        for (field, volume) in [
            ("speech volume", self.speech_volume),
            ("music volume", self.music_volume),
            ("fx volume", self.fx_volume),
        ] {
            if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
                return Err(GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    logical_path,
                    format!("{field} must be finite and between 0 and 1"),
                ));
            }
        }

        Ok(())
    }
}

/// Loads one optional profile catalog when its logical script exists.
fn optional_catalog(
    root: &DataRoot,
    path: &str,
) -> Result<Option<PlayerProfileCatalog>, GameplayError> {
    if !has_script(root, path) {
        return Ok(None);
    }

    load_player_profiles(root, path).map(Some)
}

/// Resolves one matching locale catalog or falls back to the root profile.
fn locale_profile(
    root: &DataRoot,
    path: &str,
    root_password: &str,
) -> Result<Option<ActivePlayerProfile>, GameplayError> {
    let catalog = load_player_profiles(root, path)?;
    let Some(profile) = selected_profile(&catalog) else {
        return Ok(None);
    };
    let content_control_password = if root_password.is_empty() {
        catalog.content_control_password
    } else {
        root_password.to_owned()
    };

    Ok(Some(ActivePlayerProfile {
        profile,
        content_control_password,
        source_path: Some(path.to_owned()),
    }))
}

/// Selects the `GOStart` active profile with a first-profile fallback.
fn selected_profile(catalog: &PlayerProfileCatalog) -> Option<PlayerProfile> {
    let index = usize::try_from(catalog.active_index).ok();

    index
        .and_then(|index| catalog.profiles.get(index).cloned())
        .or_else(|| catalog.profiles.first().cloned())
}

/// Returns whether one logical script exists below the data root.
fn has_script(root: &DataRoot, path: &str) -> bool {
    root.path().join(path).is_file()
}

/// Builds a safe lower-case locale configuration path from a language token.
fn locale_config_path(language: &str) -> Result<Option<String>, GameplayError> {
    let token = language.trim();

    if token.is_empty() {
        return Ok(None);
    }

    let normalized = token.to_ascii_lowercase();

    if !normalized
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
    {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            ROOT_CONFIG_PATH,
            format!("language token `{token}` is not a safe locale name"),
        ));
    }

    Ok(Some(format!("language/{normalized}/config.qvm")))
}

/// Finds the mission directory whose `mission.qvm` declares one mission id.
fn find_mission_path(root: &DataRoot, target_id: i32) -> Result<Option<String>, GameplayError> {
    let missions = root.path().join("missions");

    for location in sorted_dirs(&missions) {
        let location_path = missions.join(&location);

        for level in sorted_dirs(&location_path) {
            let script_path = location_path.join(&level).join("mission.qvm");
            let Ok(bytes) = fs::read(&script_path) else {
                continue;
            };

            if let Ok(manifest) = MissionManifest::builder()
                .logical_path("mission.qvm")
                .bytes(&bytes)
                .build()
                && manifest.mission_id == target_id
            {
                return Ok(Some(format!("{location}/{level}")));
            }
        }
    }

    Ok(None)
}

/// Lists directory names beneath one path in deterministic sorted order.
fn sorted_dirs(path: &std::path::Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .collect();

    names.sort();

    names
}
