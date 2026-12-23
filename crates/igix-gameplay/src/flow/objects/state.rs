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

/// Door open request and movement progress state.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectDoor {
    /// Whether a door interaction currently requests the open position.
    pub(in crate::flow) door_open_requested: bool,

    /// Door interpolation progress in `0..=1` from closed to open.
    pub(in crate::flow) door_progress: f32,

    /// Remaining 30 Hz ticks of an active authored lock pick.
    pub(in crate::flow) pick_remaining_ticks: Option<f64>,
}

/// Per-object looping sound identity and scripted timers.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectAudio {
    /// Authored sound definition currently playing persistently.
    pub(in crate::flow) active_sound: Option<String>,

    /// Monotonic playback generation incremented when a sound starts or changes.
    pub(in crate::flow) generation: u64,

    /// Remaining backup-power countdown ticks for a generator.
    pub(in crate::flow) generator_backup_ticks: Option<i64>,

    /// Remaining radio interval ticks before the next sound.
    pub(in crate::flow) radio_timer_ticks: Option<i64>,

    /// Deterministic random state for radio sound and interval selection.
    pub(in crate::flow) radio_random: Option<crate::random::PseudoRandomState>,

    /// Active rotation elapsed seconds gated by the object's On expression.
    pub(in crate::flow) rotation_seconds: f64,
}

/// Generic touch-by-actor interaction timing state.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectTba {
    /// Logic tick when a generic TBA interaction began.
    pub(in crate::flow) tba_in_use_at: Option<u64>,

    /// Logic tick when a generic TBA completion pulse began.
    pub(in crate::flow) tba_finished_at: Option<u64>,

    /// Remaining 30 Hz ticks of an active authored activation.
    pub(in crate::flow) activation_remaining_ticks: Option<f64>,

    /// Authored player interaction animation identifier.
    pub(in crate::flow) activate_animation_id: i32,

    /// Authored status-screen icon sprite token.
    pub(in crate::flow) status_icon: String,

    /// Authored placement activation radius in metres for `PlaceExplosiveTBA`.
    pub(in crate::flow) activate_radius_metres: Option<f32>,

    /// Authored `EditRigidObj` target task id for `PlaceExplosiveTBA`.
    pub(in crate::flow) task_id_to_place: Option<i32>,
}

/// Script-triggered object explosion countdown and spec.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectExplosion {
    /// Remaining ticks before a script-triggered explosion fires.
    pub(in crate::flow) explosion_countdown: Option<i64>,

    /// Shared explosion fields for explodable tasks.
    pub(in crate::flow) explosion_spec: Option<ExplosionSpec>,
}

/// Active state of one electric-fence task expression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::flow) struct FenceState {
    /// Whether the last evaluated `Electric Expression` rounded to non-zero.
    pub(in crate::flow) active: bool,
}

/// Switch, terminal, camera and alarm interaction state.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectCore {
    /// Logic tick when a switch press pulse began.
    pub(in crate::flow) switch_pressed_at: Option<u64>,

    /// Logic tick when a terminal hack was activated.
    pub(in crate::flow) terminal_hacked_at: Option<u64>,

    /// Remaining 30 Hz ticks of an active authored terminal hack.
    pub(in crate::flow) hack_remaining_ticks: Option<f64>,

    /// Remaining 30 Hz ticks of an active authored cabinet search.
    pub(in crate::flow) search_remaining_ticks: Option<f64>,

    /// Whether an enabled security camera may report detection.
    pub(in crate::flow) camera_active: bool,

    /// Last published alarm active state used to emit edge events.
    pub(in crate::flow) alarm_active: bool,

    /// Render-local authored task position when the declaration carries `Position`.
    pub(in crate::flow) authored_position: Option<crate::player::WorldVector>,

    /// Authored raw-axis Euler orientation when the declaration carries `Orientation`.
    pub(in crate::flow) authored_orientation: Option<igix_mission::OrientationAngles>,

    /// Rounded AI gun-holder `Team expression` owner id.
    pub(in crate::flow) ai_gun_holder_team: i32,
}

/// Internal timers and interpolation state for one object task instance.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::flow) struct ObjectState {
    /// Door open request and movement progress state.
    pub(in crate::flow) object_door: ObjectDoor,

    /// Switch, terminal, camera and alarm interaction state.
    pub(in crate::flow) object_core: ObjectCore,

    /// Generic touch-by-actor interaction timing state.
    pub(in crate::flow) object_tba: ObjectTba,

    /// Script-triggered object explosion countdown and spec.
    pub(in crate::flow) object_explosion: ObjectExplosion,

    /// Native motion, sweep or spawner behavior attached at mission load.
    pub(in crate::flow) behavior: ObjectBehavior,

    /// Authored selectable model variants for this object task.
    pub(in crate::flow) presentation: ObjectPresentation,

    /// Persistent authored object sound state and timers.
    pub(in crate::flow) audio: ObjectAudio,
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

    /// Electric fence task expression state.
    Fence {
        /// Evaluated fence activity from its authored expression.
        state: FenceState,
    },

    /// Loaded computer-map highlight marker state.
    ComputerHilight {
        /// Marker fields and live expression state.
        state: super::computer::ComputerHilightState,
    },

    /// Loaded player input recording and map-computer expression state.
    HumanPlayerInput {
        /// Input metadata and current map-computer task selector.
        state: super::input::HumanPlayerInputState,
    },

    /// Loaded ambient-area volume and sound scheduling state.
    AmbientArea {
        /// Ambient sound list, timer and fade state.
        state: super::ambient::AmbientAreaState,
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
        let Some(fields) = task_state::task_state_fields(self.task_state.task_type) else {
            return Ok(());
        };

        for field in fields {
            if task_state::task_state_float_field(self.task_state.task_type, field) {
                self.task_state
                    .reals
                    .entry((*field).to_owned())
                    .or_insert(0.0);
            } else if field.starts_with("is") {
                self.task_state
                    .flags
                    .entry((*field).to_owned())
                    .or_insert(false);
            } else {
                self.task_state
                    .integers
                    .entry((*field).to_owned())
                    .or_insert(0);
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
    match task.task_state.task_type {
        Some(TaskType::AnimTask) => initialize_run_flag(task, record, "AnimTask", false)?,
        Some(TaskType::CutScene) => initialize_run_flag(task, record, "CutScene", true)?,
        Some(TaskType::Door) => {
            task.task_state.flags.insert("isClosed".to_owned(), true);
            task.task_state
                .flags
                .insert("isLastClosed".to_owned(), true);
        }
        Some(TaskType::Switch) => {
            let initial_on = task
                .task_state
                .flags
                .get("Initial on")
                .copied()
                .ok_or_else(|| GameplayError::missing_field(record, "Switch", "Initial on"))?;

            task.task_state.flags.insert("isOn".to_owned(), initial_on);
            task.task_state
                .flags
                .insert("isLastOn".to_owned(), initial_on);
        }
        Some(
            TaskType::Terminal
            | TaskType::GenericTba
            | TaskType::PlaceExplosiveTba
            | TaskType::SecurityCameraControl,
        ) => {
            task.task_state.flags.insert("isOn".to_owned(), true);
        }
        Some(TaskType::AlarmControl) => {
            task.task_state
                .integers
                .insert("nTriggerLastTick".to_owned(), -10_000);
        }
        Some(TaskType::AiStationaryGunHolder) => {
            task.object.object_core.ai_gun_holder_team = 1;
        }
        _ => {}
    }

    Ok(())
}

/// Copies the initial run flag and optionally requires the cutscene time scale.
fn initialize_run_flag(
    task: &mut FlowTask,
    record: &GameplayTaskRecord,
    type_name: &str,
    require_time_scale: bool,
) -> Result<(), GameplayError> {
    let running = task
        .task_state
        .flags
        .get("Initial run")
        .copied()
        .ok_or_else(|| GameplayError::missing_field(record, type_name, "Initial run"))?;

    if require_time_scale && !task.task_state.reals.contains_key("Time scale") {
        return Err(GameplayError::missing_field(
            record,
            type_name,
            "Time scale",
        ));
    }

    task.task_state.flags.insert("isRun".to_owned(), running);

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
            TaskType::Terminal | TaskType::AlarmControl | TaskType::SecurityCameraControl => {
                Some(Self::Terminal)
            }
            TaskType::GenericPickup | TaskType::GunPickup | TaskType::AmmoPickup => {
                Some(Self::Pickup)
            }
            TaskType::Cabinet => Some(Self::Cabinet),
            TaskType::GenericTba | TaskType::PlaceExplosiveTba => Some(Self::GenericTba),
            _ => None,
        }
    }
}
