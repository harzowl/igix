//! Mutable flow-script state records.

use igix_qvm::expression::Scalar;

/// One registered movie-subtitle font slot and resource path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubtitleFont {
    /// Font slot index authored in `MovieSubtitle_RegisterFont`.
    pub(crate) slot: i32,

    /// Font resource path supplied for that slot.
    pub(crate) path: String,
}

/// One registered movie-subtitle text descriptor argument list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SubtitleText {
    /// Evaluated callback arguments in declared order.
    pub(crate) arguments: Vec<Scalar>,
}

/// Mission-flow script global flags, volumes, serials and UI state.
#[derive(Debug, Clone)]
pub(crate) struct FlowScriptFlags {
    /// Mission id selected by `Game_SetMission`.
    pub(crate) mission_id: Option<i32>,

    /// Whether player movement and action input remains enabled.
    pub(crate) player_input_enabled: bool,

    /// Whether the computer/menu overlay is enabled.
    pub(crate) menu_enabled: bool,

    /// Whether music playback is enabled.
    pub(crate) music_enabled: bool,

    /// Music volume set by `Game_SetMusicVolume`.
    pub(crate) music_volume: f64,

    /// Sound-effect volume set by `Game_SetSFXVolume`.
    pub(crate) sfx_volume: f64,

    /// Whether the USA locale branch is active.
    pub(crate) country_usa: bool,

    /// Whether the cut-scene break key is currently held.
    pub(crate) break_cutscene_key: bool,

    /// Current LevelFlow failure flag visible to scripts.
    pub(crate) level_failed: bool,

    /// Number of cut-scene deletion requests issued by scripts.
    pub(crate) cutscene_deletions: u64,

    /// Serial increased on each `StatusMessageScreen_ClearMessages` call.
    pub(crate) clear_messages_serial: u64,

    /// Registered subtitle font slot/path pairs.
    pub(crate) subtitle_fonts: Vec<SubtitleFont>,
}

/// Registered movie-subtitle descriptors for flow scripts.
#[derive(Debug, Clone)]
pub(crate) struct FlowScriptSubtitles {
    /// Registered movie-subtitle text descriptors.
    pub(crate) subtitle_texts: Vec<SubtitleText>,
}

/// Mutable flow-script state mutated by native expression commands.
#[derive(Debug, Clone)]
pub(crate) struct FlowScriptState {
    /// Mission-flow script global flags, volumes, serials and UI state.
    pub(crate) flags: FlowScriptFlags,

    /// Registered movie-subtitle descriptors for flow scripts.
    pub(crate) subtitles: FlowScriptSubtitles,
}

impl Default for FlowScriptState {
    fn default() -> Self {
        Self {
            flags: FlowScriptFlags {
                mission_id: None,
                player_input_enabled: true,
                menu_enabled: true,
                music_enabled: true,
                music_volume: 1.0,
                sfx_volume: 1.0,
                country_usa: false,
                break_cutscene_key: false,
                level_failed: false,
                cutscene_deletions: 0,
                clear_messages_serial: 0,
                subtitle_fonts: Vec::new(),
            },
            subtitles: FlowScriptSubtitles {
                subtitle_texts: Vec::new(),
            },
        }
    }
}
