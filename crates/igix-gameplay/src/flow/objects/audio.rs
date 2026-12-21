//! Loaded `ConditionalSound` fields and script-driven playback latch state.

use igix_core::EnginePosition;

use crate::coords::ObjectPositionExt;
use crate::error::GameplayError;
use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::types::ConditionalSoundDrive;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

use super::init::{field_bool, field_position, field_text};
use super::state::ObjectBehavior;

/// Loaded sound trigger configuration and playback latch state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct ConditionalSoundState {
    /// Loaded `SoundDef` name or simple sample name.
    sound_name: String,

    /// Render-local authored emitter position.
    position: WorldVector,

    /// Whether the sound uses the simple streaming path.
    simple: bool,

    /// Whether the condition latches playback only once.
    one_shot: bool,

    /// Whether the position is relative to the microphone.
    relative_to_microphone: bool,

    /// Whether playback started since mission load or retry.
    started: bool,

    /// Whether playback is currently marked playing.
    playing: bool,

    /// Monotonic playback start generation.
    generation: u64,
}

/// Non-latch configuration flags read from one `ConditionalSound` task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConditionalSoundFlags {
    /// Whether playback uses the simple streaming sound path.
    simple: bool,

    /// Whether playback starts at most once before a mission retry.
    one_shot: bool,

    /// Whether emitted audio tracks the currently active microphone position.
    relative_to_microphone: bool,
}

impl ConditionalSoundState {
    /// Loads required fields from one projected `ConditionalSound` record.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let sound_name = field_text(record, "SoundDef")
            .ok_or_else(|| GameplayError::missing_field(record, "ConditionalSound", "SoundDef"))?;
        let position = field_position(record, "Position")
            .ok_or_else(|| GameplayError::missing_field(record, "ConditionalSound", "Position"))?;
        let simple = field_bool(record, "Simple")
            .ok_or_else(|| GameplayError::missing_field(record, "ConditionalSound", "Simple"))?;
        let one_shot = field_bool(record, "OneShot")
            .ok_or_else(|| GameplayError::missing_field(record, "ConditionalSound", "OneShot"))?;
        let relative_to_microphone =
            field_bool(record, "Relative to microphone").ok_or_else(|| {
                GameplayError::missing_field(record, "ConditionalSound", "Relative to microphone")
            })?;

        Ok(Self {
            sound_name,
            position: position.object_to_local(origin_engine),
            simple,
            one_shot,
            relative_to_microphone,
            started: false,
            playing: false,
            generation: 0,
        })
    }

    /// Returns the loaded sound definition or simple sample name.
    fn sound_name(&self) -> &str {
        &self.sound_name
    }

    /// Returns the render-local authored emitter position.
    fn position(&self) -> WorldVector {
        self.position
    }

    /// Returns all non-latch configuration flags read from the loaded task.
    fn flags(&self) -> ConditionalSoundFlags {
        ConditionalSoundFlags {
            simple: self.simple,
            one_shot: self.one_shot,
            relative_to_microphone: self.relative_to_microphone,
        }
    }

    /// Returns whether playback has started.
    fn started(&self) -> bool {
        self.started
    }

    /// Returns whether playback is currently marked playing.
    fn playing(&self) -> bool {
        self.playing
    }

    /// Returns the current playback start generation.
    fn generation(&self) -> u64 {
        self.generation
    }

    /// Starts one new playback generation.
    fn start(&mut self) {
        self.started = true;
        self.playing = true;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Releases active playback while preserving the started latch.
    fn release(&mut self) {
        self.playing = false;
    }
}

impl MissionFlowRuntime {
    /// Evaluates one `ConditionalSound` condition latch and playback transition.
    pub(in crate::flow) fn step_conditional_sound(&mut self, index: usize) {
        let condition = self.expression_truthy(index, "Condition").unwrap_or(false);
        let previous = self.task_flag(index, "isRun");
        let one_shot = match &self.tasks[index].object.behavior {
            ObjectBehavior::ConditionalSound { state } => state.flags().one_shot,
            _ => true,
        };

        self.tasks[index].set_flag("isLastRun", previous);
        self.tasks[index].set_flag("isRun", condition);

        let started = match &self.tasks[index].object.behavior {
            ObjectBehavior::ConditionalSound { state } => state.started(),
            _ => true,
        };

        if !one_shot || !started {
            if !condition {
                if let ObjectBehavior::ConditionalSound { state } =
                    &mut self.tasks[index].object.behavior
                {
                    state.release();
                }
            } else if !previous
                && let ObjectBehavior::ConditionalSound { state } =
                    &mut self.tasks[index].object.behavior
            {
                state.start();

                let tick = self.tick as i64;

                self.tasks[index].set_integer("nPlayTick", tick);
            }
        }

        if let ObjectBehavior::ConditionalSound { state } = &self.tasks[index].object.behavior {
            let playing = state.playing();

            self.tasks[index].set_flag("isPlaying", playing);
        }

        self.sync_task_symbols(index);
    }

    /// Returns current `ConditionalSound` configurations and playback latches.
    #[must_use]
    pub fn conditional_sound_drives(&self) -> Vec<ConditionalSoundDrive> {
        self.tasks
            .iter()
            .filter_map(|task| {
                let ObjectBehavior::ConditionalSound { state } = &task.object.behavior else {
                    return None;
                };
                let flags = state.flags();

                Some(ConditionalSoundDrive {
                    sound_task_id: task.task_id,
                    sound_name: state.sound_name().to_owned(),
                    position: state.position(),
                    simple: flags.simple,
                    one_shot: flags.one_shot,
                    relative_to_microphone: flags.relative_to_microphone,
                    running: task.flags.get("isRun").copied().unwrap_or(false),
                    started: state.started(),
                    playing: state.playing(),
                    generation: state.generation(),
                })
            })
            .collect()
    }
}
