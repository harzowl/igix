//! Object task-state defaults and per-object internal state storage.

use igix_mission::TaskType;

use crate::error::GameplayError;
use crate::mission::{GameplayTaskRecord, task_state};

use crate::flow::types::ExplosionSpec;

use super::super::state::FlowTask;
use super::effects::{MineFieldState, RainState, SmokeState};
use super::{
    anim::AnimTaskState, area::AreaState, audio::ConditionalSoundState, door::DoorState,
    elevator::ElevatorState, guard::GuardGeneratorState,
};
use super::{presentation::ObjectPresentation, scamera::ScameraState, status::StatusMessageState};

/// Internal timers and interpolation state for one object task instance.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectState {
    /// Whether a door interaction currently requests the open position.
    pub(in crate::flow) door_open_requested: bool,

    /// Door interpolation progress in `0..=1` from closed to open.
    pub(in crate::flow) door_progress: f32,

    /// Logic tick when a switch press pulse began.
    pub(in crate::flow) switch_pressed_at: Option<u64>,

    /// Logic tick when a terminal hack was activated.
    pub(in crate::flow) terminal_hacked_at: Option<u64>,

    /// Logic tick when a generic TBA interaction began.
    pub(in crate::flow) tba_in_use_at: Option<u64>,

    /// Logic tick when a generic TBA completion pulse began.
    pub(in crate::flow) tba_finished_at: Option<u64>,

    /// Remaining ticks before a script-triggered explosion fires.
    pub(in crate::flow) explosion_countdown: Option<i64>,

    /// Whether an enabled security camera may report detection.
    pub(in crate::flow) camera_active: bool,

    /// Last published alarm active state used to emit edge events.
    pub(in crate::flow) alarm_active: bool,

    /// Native motion, sweep or spawner behavior attached at mission load.
    pub(in crate::flow) behavior: ObjectBehavior,

    /// Authored selectable model variants for this object task.
    pub(in crate::flow) presentation: ObjectPresentation,

    /// Render-local authored task position when the declaration carries `Position`.
    pub(in crate::flow) authored_position: Option<crate::player::WorldVector>,

    /// Shared explosion fields for explodable tasks.
    pub(in crate::flow) explosion_spec: Option<ExplosionSpec>,
}

/// Authored native behavior state attached to one object task.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) enum ObjectBehavior {
    /// No native behavior state attached.
    #[default]
    None,

    /// Scripted keyframe parameter stream targeting a linked task.
    AnimTask {
        /// Decoded stream and linked target state.
        state: AnimTaskState,
    },

    /// Script-driven conditional sound playback state.
    ConditionalSound {
        /// Loaded sound fields and playback latch state.
        state: ConditionalSoundState,
    },

    /// Loaded door placement and authored motion fields.
    Door {
        /// Door geometry and open-pose calculation state.
        state: DoorState,
    },

    /// Loaded oriented volume and criteria state.
    Area {
        /// Area geometry and criteria mask.
        state: AreaState,
    },

    /// Loaded status message presentation and send state.
    StatusMessage {
        /// Loaded message fields and send-edge tracking.
        state: StatusMessageState,
    },

    /// Elevator spline travel state.
    Elevator {
        /// Elevator path, speed and floor state.
        state: ElevatorState,
    },

    /// Security camera sweep and detection state.
    Scamera {
        /// Camera sweep, cone and detection state.
        state: ScameraState,
    },

    /// Guard generator template spawning state.
    GuardGenerator {
        /// Generator counters and resolved template references.
        state: GuardGeneratorState,
    },

    /// Authored smoke emitter state.
    Smoke {
        /// Emitter configuration and particle accumulator.
        state: SmokeState,
    },

    /// Viewport weather fade state.
    Rain {
        /// Authored weather configuration and current fade.
        state: RainState,
    },

    /// Authored mine-field detonation schedule.
    MineField {
        /// Embedded explosion fields and countdown state.
        state: MineFieldState,
    },
}

impl ObjectState {
    /// Returns the loaded text key when this task is a status message.
    pub(in crate::flow) fn status_message_text_key(&self) -> Option<String> {
        if let ObjectBehavior::StatusMessage { state } = &self.behavior {
            return Some(state.text_key.clone());
        }

        None
    }

    /// Stores the resolved localized character count for a status message.
    pub(in crate::flow) fn set_status_message_resolved_chars(&mut self, count: usize) {
        if let ObjectBehavior::StatusMessage { state } = &mut self.behavior {
            state.resolved_chars = count;
        }
    }
}

impl FlowTask {
    /// Initializes default and authored task-state fields for one task instance.
    pub(in crate::flow) fn initialize_task_state(
        &mut self,
        record: &GameplayTaskRecord,
    ) -> Result<(), GameplayError> {
        let Some(fields) = task_state::task_state_fields(self.task_type) else {
            return Ok(());
        };

        for field in fields {
            if task_state::task_state_float_field(self.task_type, field) {
                self.reals.entry((*field).to_owned()).or_insert(0.0);
            } else if field.starts_with("is") {
                self.flags.entry((*field).to_owned()).or_insert(false);
            } else {
                self.integers.entry((*field).to_owned()).or_insert(0);
            }
        }

        initialize_authored_defaults(self, record)
    }
}

/// Applies recovered per-type initial values to one object task.
fn initialize_authored_defaults(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
) -> Result<(), GameplayError> {
    match task.task_type {
        Some(TaskType::AnimTask) => {
            let running =
                task.flags.get("Initial run").copied().ok_or_else(|| {
                    GameplayError::missing_field(record, "AnimTask", "Initial run")
                })?;

            task.flags.insert("isRun".to_owned(), running);
        }
        Some(TaskType::CutScene) => {
            let running =
                task.flags.get("Initial run").copied().ok_or_else(|| {
                    GameplayError::missing_field(record, "CutScene", "Initial run")
                })?;

            if !task.reals.contains_key("Time scale") {
                return Err(GameplayError::missing_field(
                    record,
                    "CutScene",
                    "Time scale",
                ));
            }

            task.flags.insert("isRun".to_owned(), running);
        }
        Some(TaskType::Door) => {
            task.flags.insert("isClosed".to_owned(), true);
            task.flags.insert("isLastClosed".to_owned(), true);
        }
        Some(TaskType::Switch) => {
            let initial_on = task
                .flags
                .get("Initial on")
                .copied()
                .ok_or_else(|| GameplayError::missing_field(record, "Switch", "Initial on"))?;

            task.flags.insert("isOn".to_owned(), initial_on);
            task.flags.insert("isLastOn".to_owned(), initial_on);
        }
        Some(
            TaskType::Terminal
            | TaskType::GenericTba
            | TaskType::PlaceExplosiveTba
            | TaskType::SecurityCameraControl,
        ) => {
            task.flags.insert("isOn".to_owned(), true);
        }
        Some(TaskType::AlarmControl) => {
            task.integers.insert("nTriggerLastTick".to_owned(), -10_000);
        }
        _ => {}
    }

    Ok(())
}

/// Interaction handler selected by one object task type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InteractableKind {
    /// Door lock or open request handler.
    Door,

    /// Switch press pulse handler.
    Switch,

    /// Terminal hack handler.
    Terminal,

    /// Pickup collection handler.
    Pickup,

    /// Cabinet search handler.
    Cabinet,

    /// Generic TBA use and completion handler.
    GenericTba,
}

impl InteractableKind {
    /// Maps one resolved object task type to its interaction handler.
    pub(super) fn from_task_type(task_type: Option<TaskType>) -> Option<Self> {
        match task_type? {
            TaskType::Door => Some(Self::Door),
            TaskType::Switch => Some(Self::Switch),
            TaskType::Terminal => Some(Self::Terminal),
            TaskType::GenericPickup | TaskType::GunPickup | TaskType::AmmoPickup => {
                Some(Self::Pickup)
            }
            TaskType::Cabinet => Some(Self::Cabinet),
            TaskType::GenericTba | TaskType::PlaceExplosiveTba => Some(Self::GenericTba),
            _ => None,
        }
    }
}
