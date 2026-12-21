//! Player profile component records and defaults.

/// One scripted input remap preserving action, device and key labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileInputRemap {
    /// Action label or decimal code from `GOInRemap` argument zero.
    pub action: String,

    /// Device label or decimal code from argument one.
    pub device: String,

    /// Key label or decimal code from argument two.
    pub key: String,
}

/// Player profile mouse inversion and sensitivity settings.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerMouse {
    /// Mouse-invert toggle stored from `GOInMouInv`.
    pub mouse_invert: i32,

    /// Mouse sensitivity stored from `GOInMouSens`.
    pub mouse_sensitivity: f32,
}

/// Player profile display resolution and colour-depth settings.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDisplay {
    /// Display width in pixels from `GOGfxDisp` argument zero.
    pub display_width: i32,

    /// Display height in pixels from `GOGfxDisp` argument one.
    pub display_height: i32,

    /// Display bit depth from `GOGfxDisp` argument two (32 in shipped profiles).
    pub display_bpp: i32,
}

/// Player profile speech playback toggle and volume.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSpeech {
    /// Whether speech playback is enabled by `GOSoundSpeech` argument zero.
    pub speech_enabled: bool,

    /// Speech volume stored from `GOSoundSpeech` argument one.
    pub speech_volume: f32,
}

/// Player profile music playback toggle and volume.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerMusic {
    /// Whether music playback is enabled by `GOSoundMusic` argument zero.
    pub music_enabled: bool,

    /// Music volume stored from `GOSoundMusic` argument one.
    pub music_volume: f32,
}

/// Player profile sound-effects toggle and volume.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerFx {
    /// Sound-effects enabled flag.
    pub fx_enabled: bool,

    /// Sound-effects volume.
    pub fx_volume: f32,
}

/// Player profile identity, locale, gamma and difficulty settings.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerCore {
    /// Profile player name.
    pub name: String,

    /// Active mission id selected by `GOActiveMission`.
    pub active_mission: i32,

    /// Input remap entries in script order.
    pub remaps: Vec<ProfileInputRemap>,

    /// Graphics device name from `GOGfxDevice`.
    pub graphics_device: String,

    /// Gamma value from `GOGfxGamma`.
    pub gamma: f32,

    /// Language token from `GOGameLang`.
    pub language: String,

    /// Difficulty token from `GOGameDiff`.
    pub difficulty: String,

    /// Blood toggle from `GOIsBlood`.
    pub blood_enabled: bool,

    /// Performance option value from `GOGfxPerformance`.
    pub performance: i32,
}

impl Default for PlayerCore {
    fn default() -> Self {
        Self {
            name: String::new(),
            active_mission: 1,
            remaps: Vec::new(),
            graphics_device: String::new(),
            gamma: 1.0,
            language: "ENGLISH".to_owned(),
            difficulty: "GD_2".to_owned(),
            blood_enabled: true,
            performance: 0,
        }
    }
}

/// One player profile parsed from a configuration QVM script.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerProfile {
    /// Player profile identity, locale, gamma and difficulty settings.
    pub player_core: PlayerCore,

    /// Player profile mouse inversion and sensitivity settings.
    pub player_mouse: PlayerMouse,

    /// Player profile display resolution and colour-depth settings.
    pub player_display: PlayerDisplay,

    /// Player profile speech playback toggle and volume.
    pub player_speech: PlayerSpeech,

    /// Player profile music playback toggle and volume.
    pub player_music: PlayerMusic,

    /// Player profile sound-effects toggle and volume.
    pub player_fx: PlayerFx,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        Self {
            player_core: PlayerCore::default(),
            player_mouse: PlayerMouse {
                mouse_invert: 1,
                mouse_sensitivity: 0.4,
            },
            player_display: PlayerDisplay {
                display_width: 640,
                display_height: 480,
                display_bpp: 32,
            },
            player_speech: PlayerSpeech {
                speech_enabled: true,
                speech_volume: 1.0,
            },
            player_music: PlayerMusic {
                music_enabled: true,
                music_volume: 1.0,
            },
            player_fx: PlayerFx {
                fx_enabled: true,
                fx_volume: 1.0,
            },
        }
    }
}
