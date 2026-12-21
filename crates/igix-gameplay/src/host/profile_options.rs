//! Profile options exposed by an integrated gameplay session.

use crate::error::GameplayError;
use crate::player_profile::{ActivePlayerProfile, GameplayAudioSettings};

use super::GameplaySession;

impl GameplaySession {
    /// Reapplies profile locale and initial audio options to the active flow state.
    pub(super) fn apply_profile_options(&mut self) {
        let country_usa = self.session_runtime.profile.active_profile.country_usa();
        let audio = self.session_runtime.profile.audio;
        let flow = &mut self.session_flow.flow;

        flow.set_country_usa(country_usa);
        flow.set_music_enabled(audio.music_enabled);
        flow.set_music_volume(f64::from(audio.music_volume));
        flow.set_sfx_volume(if audio.fx_enabled {
            f64::from(audio.fx_volume)
        } else {
            0.0
        });
    }

    /// Returns the active player profile loaded for this session.
    #[must_use]
    pub fn active_profile(&self) -> &ActivePlayerProfile {
        &self.session_runtime.profile.active_profile
    }

    /// Returns the active profile player name.
    #[must_use]
    pub fn profile_name(&self) -> &str {
        self.session_runtime.profile.active_profile.name()
    }

    /// Returns whether the active locale selects the USA mission-flow branch.
    #[must_use]
    pub fn country_usa(&self) -> bool {
        self.session_flow.flow.country_usa()
    }

    /// Returns whether blood playback is enabled after content-control locking.
    #[must_use]
    pub fn blood_enabled(&self) -> bool {
        let profile_enabled = self
            .session_runtime
            .profile
            .active_profile
            .profile
            .player_core
            .blood_enabled;
        let locked = self.content_control_locked();

        profile_enabled && (!locked || self.session_runtime.profile.content_control_unlocked)
    }

    /// Returns whether a non-empty content-control password is still locked.
    #[must_use]
    pub fn content_control_locked(&self) -> bool {
        self.session_runtime
            .profile
            .active_profile
            .content_control_locked()
            && !self.session_runtime.profile.content_control_unlocked
    }

    /// Unlocks content control when the supplied password matches the profile.
    pub fn unlock_content_control(&mut self, password: &str) -> bool {
        if !self
            .session_runtime
            .profile
            .active_profile
            .content_control_locked()
        {
            return true;
        }

        if password
            != self
                .session_runtime
                .profile
                .active_profile
                .content_control_password
        {
            return false;
        }

        self.session_runtime.profile.content_control_unlocked = true;

        true
    }

    /// Replaces initial audio options and reapplies them to the current flow state.
    pub fn set_audio_settings(
        &mut self,
        settings: GameplayAudioSettings,
    ) -> Result<(), GameplayError> {
        let logical_path = self
            .session_runtime
            .profile
            .active_profile
            .source_path
            .clone()
            .unwrap_or_else(|| "config.qvm".to_owned());

        settings.validate(&logical_path)?;
        self.session_runtime.profile.audio = settings;
        self.apply_profile_options();

        Ok(())
    }

    /// Returns whether the speech channel is enabled.
    #[must_use]
    pub fn speech_enabled(&self) -> bool {
        self.session_runtime.profile.audio.speech_enabled
    }

    /// Returns the active speech channel gain in zero through one.
    #[must_use]
    pub fn speech_volume(&self) -> f32 {
        self.session_runtime.profile.audio.speech_volume
    }

    /// Returns whether the sound-effect channel is enabled.
    #[must_use]
    pub fn fx_enabled(&self) -> bool {
        self.session_runtime.profile.audio.fx_enabled
    }

    /// Returns the sound-effect volume multiplier before mission flow overrides.
    #[must_use]
    pub fn fx_volume(&self) -> f32 {
        self.session_runtime.profile.audio.fx_volume
    }
}
