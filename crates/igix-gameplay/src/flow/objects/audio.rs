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
    /// Render-local authored emitter position.
    position: WorldVector,

    /// Shared playback identity and latch state.
    playback: crate::flow::types::ConditionalSoundPlayback,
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
            playback: crate::flow::types::ConditionalSoundPlayback {
                sound_name,
                simple,
                one_shot,
                relative_to_microphone,
                started: false,
                playing: false,
                generation: 0,
            },
            position: position.object_to_local(origin_engine),
        })
    }

    /// Returns the loaded sound definition or simple sample name.
    fn sound_name(&self) -> &str {
        &self.playback.sound_name
    }

    /// Returns the render-local authored emitter position.
    fn position(&self) -> WorldVector {
        self.position
    }

    /// Returns all non-latch configuration flags read from the loaded task.
    fn flags(&self) -> ConditionalSoundFlags {
        ConditionalSoundFlags {
            simple: self.playback.simple,
            one_shot: self.playback.one_shot,
            relative_to_microphone: self.playback.relative_to_microphone,
        }
    }

    /// Returns whether playback has started.
    fn started(&self) -> bool {
        self.playback.started
    }

    /// Returns whether playback is currently marked playing.
    fn playing(&self) -> bool {
        self.playback.playing
    }

    /// Returns the current playback start generation.
    fn generation(&self) -> u64 {
        self.playback.generation
    }

    /// Starts one new playback generation.
    fn start(&mut self) {
        self.playback.started = true;
        self.playback.playing = true;
        self.playback.generation = self.playback.generation.wrapping_add(1);
    }

    /// Releases active playback while preserving the started latch.
    fn release(&mut self) {
        self.playback.playing = false;
    }
}

impl MissionFlowRuntime {
    /// Evaluates one `ConditionalSound` condition latch and playback transition.
    pub(in crate::flow) fn step_conditional_sound(&mut self, index: usize) {
        let parent_enabled = self.execution.tasks[index]
            .runtime_state
            .container_ancestors
            .iter()
            .all(|parent| {
                self.execution.tasks.get(*parent).is_some_and(|task| {
                    task.task_state.flags.get("isRun").copied().unwrap_or(false)
                })
            });
        let condition =
            parent_enabled && self.expression_truthy(index, "Condition").unwrap_or(false);
        let previous = self.task_flag(index, "isRun");
        let one_shot = match &self.execution.tasks[index].object.behavior {
            ObjectBehavior::ConditionalSound { state } => state.flags().one_shot,
            _ => true,
        };

        self.execution.tasks[index].set_flag("isLastRun", previous);
        self.execution.tasks[index].set_flag("isRun", condition);

        let started = match &self.execution.tasks[index].object.behavior {
            ObjectBehavior::ConditionalSound { state } => state.started(),
            _ => true,
        };

        if !parent_enabled {
            if let ObjectBehavior::ConditionalSound { state } =
                &mut self.execution.tasks[index].object.behavior
            {
                state.release();
            }
        } else if !one_shot || !started {
            if !condition {
                if let ObjectBehavior::ConditionalSound { state } =
                    &mut self.execution.tasks[index].object.behavior
                {
                    state.release();
                }
            } else if !previous
                && let ObjectBehavior::ConditionalSound { state } =
                    &mut self.execution.tasks[index].object.behavior
            {
                state.start();

                let tick = self.execution.tick as i64;

                self.execution.tasks[index].set_integer("nPlayTick", tick);
            }
        }

        if let ObjectBehavior::ConditionalSound { state } =
            &self.execution.tasks[index].object.behavior
        {
            let playing = state.playing();

            self.execution.tasks[index].set_flag("isPlaying", playing);
        }

        self.sync_task_symbols(index);
    }

    /// Returns current `ConditionalSound` configurations and playback latches.
    #[must_use]
    pub fn conditional_sound_drives(&self) -> Vec<ConditionalSoundDrive> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| {
                let ObjectBehavior::ConditionalSound { state } = &task.object.behavior else {
                    return None;
                };
                let flags = state.flags();

                Some(ConditionalSoundDrive {
                    sound_task_id: task.task_state.task_id,
                    running: task.task_state.flags.get("isRun").copied().unwrap_or(false),
                    playback: crate::flow::types::ConditionalSoundPlayback {
                        sound_name: state.sound_name().to_owned(),
                        simple: flags.simple,
                        one_shot: flags.one_shot,
                        relative_to_microphone: flags.relative_to_microphone,
                        started: state.started(),
                        playing: state.playing(),
                        generation: state.generation(),
                    },
                    position: state.position(),
                })
            })
            .collect()
    }
}
