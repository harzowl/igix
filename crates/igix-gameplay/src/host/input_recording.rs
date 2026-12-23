//! Authored `HumanPlayerInput` action recording and playback.

use igix_assets::DataRoot;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{HumanInputConfig, MissionFlowRuntime};
use crate::player::{PlayerInput, PlayerWeaponInput};

/// Number of recovered 32-bit action-state words per recording tick.
pub(super) const RECORD_FLOAT_COUNT: usize = 40;

/// Byte width of one serialized action-state tick.
pub(super) const RECORD_BYTE_COUNT: usize = RECORD_FLOAT_COUNT * 4;

/// Maximum recovered recording length in ticks.
pub(super) const MAX_RECORDED_TICKS: usize = 9000;

/// Action indices matching the recovered human input parameter order.
mod index {
    /// Analog X strafe axis.
    pub(super) const ANALOG_X: usize = 0;

    /// Analog Y forward axis.
    pub(super) const ANALOG_Y: usize = 1;

    /// Digital left-movement action.
    pub(super) const LEFT: usize = 2;

    /// Digital right-movement action.
    pub(super) const RIGHT: usize = 3;

    /// Digital forward-movement action.
    pub(super) const UP: usize = 4;

    /// Digital backward-movement action.
    pub(super) const DOWN: usize = 5;

    /// Primary-fire action.
    pub(super) const FIRE: usize = 6;

    /// Alternate-fire action.
    pub(super) const ALTERNATE_FIRE: usize = 7;

    /// Reload action.
    pub(super) const RELOAD: usize = 8;

    /// Activate/interact action.
    pub(super) const ACTIVATE: usize = 9;

    /// Crouch action.
    pub(super) const CROUCH: usize = 10;

    /// Jump action.
    pub(super) const JUMP: usize = 11;

    /// Next-weapon action.
    pub(super) const NEXT_WEAPON: usize = 12;

    /// Peek/lean action.
    pub(super) const PEEK: usize = 13;

    /// Zoom-in action.
    pub(super) const ZOOM_IN: usize = 16;

    /// Zoom-out action.
    pub(super) const ZOOM_OUT: usize = 17;

    /// Binocular-toggle action slot.
    pub(super) const BINOCULARS: usize = 35;

    /// Previous-weapon action slot.
    pub(super) const PREVIOUS_WEAPON: usize = 36;

    /// Weapon category selector slot.
    pub(super) const WEAPON_CATEGORY: usize = 37;
}

/// One recovered 40-word action-state record.
#[derive(Debug, Clone)]
struct InputWords {
    /// Per-action float values in recovered parameter order.
    values: Vec<f32>,
}

impl InputWords {
    /// Creates one zeroed action-state record.
    fn zeroed() -> Self {
        Self {
            values: vec![0.0; RECORD_FLOAT_COUNT],
        }
    }

    /// Reads one action word by index.
    fn get(&self, index: usize) -> f32 {
        self.values[index]
    }

    /// Writes one action word by index.
    fn set(&mut self, index: usize, value: f32) {
        self.values[index] = value;
    }

    /// Returns the first non-finite word index when present.
    fn non_finite(&self) -> Option<usize> {
        self.values.iter().position(|word| !word.is_finite())
    }
}

/// Recording or playback mode selected by authored task flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InputJournalMode {
    /// Record live player input into the authored file.
    Record,

    /// Replay stored player input until the recording is exhausted.
    Playback,
}

/// Mutable action recording or playback cursor for one mission session.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct InputJournal {
    /// Selected recording or playback mode.
    mode: InputJournalMode,

    /// Authored relative file path from the `HumanPlayerInput` task.
    file: String,

    /// Buffered live inputs when recording.
    recording: Vec<PlayerInput>,

    /// Decoded inputs when playing back.
    playback: Vec<PlayerInput>,

    /// Next playback input index.
    playback_index: usize,
}

impl InputJournal {
    /// Creates a journal from the mission flow configuration when active.
    pub(super) fn from_flow(
        root: &DataRoot,
        flow: &MissionFlowRuntime,
    ) -> Result<Option<Self>, GameplayError> {
        let Some(config) = flow.human_input_config() else {
            return Ok(None);
        };

        Self::from_config(root, &config)
    }

    /// Loads or initializes the journal from one authored configuration.
    pub(super) fn from_config(
        root: &DataRoot,
        config: &HumanInputConfig,
    ) -> Result<Option<Self>, GameplayError> {
        if config.record {
            validate_file(&config.file)?;

            return Ok(Some(Self {
                mode: InputJournalMode::Record,
                file: config.file.clone(),
                recording: Vec::new(),
                playback: Vec::new(),
                playback_index: 0,
            }));
        }

        if config.playback {
            validate_file(&config.file)?;

            let bytes = root
                .read_relative(&config.file)
                .map_err(|error| GameplayError::from_asset(&error))?;
            let playback = decode_records(&bytes, &config.file)?;

            return Ok(Some(Self {
                mode: InputJournalMode::Playback,
                file: config.file.clone(),
                recording: Vec::new(),
                playback,
                playback_index: 0,
            }));
        }

        Ok(None)
    }

    /// Returns the active recording or playback mode.
    #[cfg(test)]
    pub(super) fn mode(&self) -> InputJournalMode {
        self.mode
    }

    /// Resets playback cursor and buffered recording state for a retry.
    pub(super) fn reset(&mut self) {
        self.recording.clear();
        self.playback_index = 0;
    }

    /// Applies recording or playback to one live player input tick.
    pub(super) fn prepare_input(
        &mut self,
        root: &DataRoot,
        live: PlayerInput,
    ) -> Result<PlayerInput, GameplayError> {
        match self.mode {
            InputJournalMode::Record => self.record_input(root, live),
            InputJournalMode::Playback => Ok(self.replay_input(live)),
        }
    }

    /// Records one tick and persists the current recording file.
    fn record_input(
        &mut self,
        root: &DataRoot,
        live: PlayerInput,
    ) -> Result<PlayerInput, GameplayError> {
        if self.recording.len() >= MAX_RECORDED_TICKS {
            return Ok(live);
        }

        self.recording.push(live);

        let bytes = encode_player_inputs(&self.recording);

        root.write_relative(&self.file, &bytes)
            .map_err(|error| GameplayError::from_asset(&error))?;

        Ok(live)
    }

    /// Advances the playback cursor, falling back to live input when exhausted.
    fn replay_input(&mut self, live: PlayerInput) -> PlayerInput {
        let Some(input) = self.playback.get(self.playback_index).copied() else {
            return live;
        };

        self.playback_index += 1;

        input
    }
}

/// Validates one required non-empty relative recording path.
fn validate_file(file: &str) -> Result<(), GameplayError> {
    if file.trim().is_empty() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            "HumanPlayerInput",
            "recording/playback file path must not be empty",
        ));
    }

    Ok(())
}

/// Serializes a sequence of player inputs into fixed 40-word records.
pub(crate) fn encode_player_inputs(inputs: &[PlayerInput]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(inputs.len() * RECORD_BYTE_COUNT);

    for input in inputs {
        let words = encode_player_input(input);

        for word in words.values {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }

    bytes
}

/// Encodes one live player input into the recovered 40-float action layout.
fn encode_player_input(input: &PlayerInput) -> InputWords {
    let mut words = InputWords::zeroed();

    words.set(index::ANALOG_X, flag(input.right) - flag(input.left));
    words.set(index::ANALOG_Y, flag(input.forward) - flag(input.backward));
    words.set(index::LEFT, flag(input.left));
    words.set(index::RIGHT, flag(input.right));
    words.set(index::UP, flag(input.forward));
    words.set(index::DOWN, flag(input.backward));
    words.set(index::FIRE, flag(input.fire));
    words.set(index::ALTERNATE_FIRE, flag(input.weapon.alternate_fire));
    words.set(index::RELOAD, flag(input.reload));
    words.set(index::ACTIVATE, flag(input.interact));
    words.set(index::CROUCH, flag(input.crouch));
    words.set(index::JUMP, flag(input.jump));
    words.set(index::NEXT_WEAPON, flag(input.weapon.next_weapon));
    words.set(index::PEEK, flag(input.peek));
    words.set(index::ZOOM_IN, flag(input.weapon.zoom_in));
    words.set(index::ZOOM_OUT, flag(input.weapon.zoom_out));
    words.set(index::BINOCULARS, flag(input.weapon.binoculars));
    words.set(index::PREVIOUS_WEAPON, flag(input.weapon.previous_weapon));

    if let Some(slot) = input.weapon.weapon_category {
        words.set(index::WEAPON_CATEGORY, f32::from(slot) + 1.0);
    }

    words
}

/// Decodes one complete recording file into player inputs.
fn decode_records(bytes: &[u8], file: &str) -> Result<Vec<PlayerInput>, GameplayError> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(RECORD_BYTE_COUNT) {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            file,
            format!(
                "input recording length {} is not a positive multiple of {RECORD_BYTE_COUNT}",
                bytes.len()
            ),
        ));
    }

    let mut inputs = Vec::with_capacity(bytes.len() / RECORD_BYTE_COUNT);

    for (record_index, chunk) in bytes.chunks_exact(RECORD_BYTE_COUNT).enumerate() {
        let mut words = InputWords::zeroed();

        for (index, word) in chunk.chunks_exact(4).enumerate() {
            let raw: [u8; 4] = word.try_into().expect("four-byte word");
            words.set(index, f32::from_le_bytes(raw));
        }

        inputs.push(decode_player_input(&words, file, record_index)?);
    }

    Ok(inputs)
}

/// Decodes one 40-word action record into a live player input.
fn decode_player_input(
    words: &InputWords,
    file: &str,
    record_index: usize,
) -> Result<PlayerInput, GameplayError> {
    if let Some(index) = words.non_finite() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            file,
            format!("input recording record {record_index} has non-finite word {index}"),
        ));
    }

    let active = |index: usize| words.get(index) > 0.5;

    Ok(PlayerInput {
        forward: words.get(index::ANALOG_Y) > 0.001 || active(index::UP),
        backward: words.get(index::ANALOG_Y) < -0.001 || active(index::DOWN),
        left: words.get(index::ANALOG_X) < -0.001 || active(index::LEFT),
        right: words.get(index::ANALOG_X) > 0.001 || active(index::RIGHT),
        jump: active(index::JUMP),
        crouch: active(index::CROUCH),
        interact: active(index::ACTIVATE),
        peek: active(index::PEEK),
        fire: active(index::FIRE),
        reload: active(index::RELOAD),
        weapon: PlayerWeaponInput {
            alternate_fire: active(index::ALTERNATE_FIRE),
            binoculars: active(index::BINOCULARS),
            zoom_in: active(index::ZOOM_IN),
            zoom_out: active(index::ZOOM_OUT),
            next_weapon: active(index::NEXT_WEAPON),
            previous_weapon: active(index::PREVIOUS_WEAPON),
            weapon_category: decode_category(
                words.get(index::WEAPON_CATEGORY),
                file,
                record_index,
            )?,
        },
    })
}

/// Decodes one zero-or-one-based weapon category selector.
fn decode_category(
    value: f32,
    file: &str,
    record_index: usize,
) -> Result<Option<u8>, GameplayError> {
    if value <= 0.5 {
        return Ok(None);
    }

    let rounded = value.round();

    if !(1.0..=9.0).contains(&rounded) {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            file,
            format!("input recording record {record_index} has invalid weapon category {value}"),
        ));
    }

    Ok(Some((rounded as u8) - 1))
}

/// Converts one boolean flag into its recovered float action value.
fn flag(value: bool) -> f32 {
    if value { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    /// Builds a validated temp root for recording tests.
    fn temp_root() -> (tempfile::TempDir, DataRoot) {
        let temp = tempdir().expect("temp dir");
        let path = temp.path().join("root");

        fs::create_dir_all(path.join("missions")).expect("missions dir");

        let root = DataRoot::open(&path).expect("data root");

        (temp, root)
    }

    /// Builds an input exercising every persisted field.
    fn full_input() -> PlayerInput {
        PlayerInput {
            forward: true,
            backward: false,
            left: false,
            right: true,
            jump: true,
            crouch: false,
            interact: true,
            peek: true,
            fire: true,
            reload: true,
            weapon: PlayerWeaponInput {
                alternate_fire: true,
                binoculars: true,
                zoom_in: true,
                zoom_out: false,
                next_weapon: true,
                previous_weapon: true,
                weapon_category: Some(4),
            },
        }
    }

    /// Builds one config with both flags and the supplied file path.
    fn config(record: bool, playback: bool, file: &str) -> HumanInputConfig {
        HumanInputConfig {
            record,
            playback,
            file: file.to_owned(),
        }
    }

    #[test]
    fn recorded_file_round_trips_through_playback() {
        let (_temp, root) = temp_root();
        let live = full_input();
        let mut journal =
            InputJournal::from_config(&root, &config(true, false, "missions/rec.bin"))
                .expect("record config")
                .expect("recording journal");

        assert_eq!(journal.mode(), InputJournalMode::Record);
        assert_eq!(journal.prepare_input(&root, live).expect("record"), live);

        let mut playback =
            InputJournal::from_config(&root, &config(false, true, "missions/rec.bin"))
                .expect("playback config")
                .expect("playback journal");

        assert_eq!(playback.mode(), InputJournalMode::Playback);
        assert_eq!(
            playback
                .prepare_input(&root, PlayerInput::default())
                .expect("playback"),
            live
        );
        assert_eq!(
            playback
                .prepare_input(&root, PlayerInput::default())
                .expect("exhausted playback"),
            PlayerInput::default()
        );
    }

    #[test]
    fn playback_rejects_missing_and_malformed_recordings() {
        let (_temp, root) = temp_root();
        let missing =
            InputJournal::from_config(&root, &config(false, true, "missions/missing.bin"))
                .expect_err("missing playback file");

        assert_eq!(missing.kind(), GameplayErrorKind::Asset);

        root.write_relative("missions/bad.bin", &[1, 2, 3])
            .expect("write malformed");

        let malformed = InputJournal::from_config(&root, &config(false, true, "missions/bad.bin"))
            .expect_err("short playback file");

        assert_eq!(malformed.kind(), GameplayErrorKind::InvalidValue);

        let empty = InputJournal::from_config(&root, &config(true, false, " "))
            .expect_err("empty record path");

        assert_eq!(empty.kind(), GameplayErrorKind::InvalidValue);
    }
}
