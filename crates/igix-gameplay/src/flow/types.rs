//! Mission-flow outcome, HUD snapshot and object runtime event types.

use igix_mission::OrientationAngles;

use crate::player::WorldVector;

pub use super::types_effects::{ExplosionSpec, MissionEffectEvent, WeatherState};

mod drives;

pub use drives::{
    AnimTaskDispatch, AnimTaskDrive, ConditionalSoundDrive, ConditionalSoundPlayback,
    RotatingObjectClock,
};

/// One active ambient-area sound source snapshot for host playback.
#[derive(Debug, Clone, PartialEq)]
pub struct AmbientSoundState {
    /// Raw mission task index owning the ambient area.
    pub raw_task_index: usize,

    /// Script task id owning the ambient area.
    pub task_id: i32,

    /// Selected ambient sound definition name.
    pub sound_name: String,

    /// Render-local emitter/listener position in metres.
    pub position: WorldVector,

    /// Current fading volume in `0..=1`.
    pub volume: f32,

    /// Monotonic generation incremented when the selected sound changes.
    pub generation: u64,
}

/// Live AI stationary gun-holder expression, team and view-cone state.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGunHolderState {
    /// Script task id of the `AIStationaryGunHolder` task.
    pub task_id: i32,

    /// Whether the authored `On expression` currently evaluates true.
    pub active: bool,

    /// Rounded `Team expression` owner/team id, defaulting to one.
    pub team: i32,

    /// Authored view-cone alpha angle in degrees.
    pub viewcone_alpha_degrees: f32,

    /// Authored view-cone gamma angle in degrees.
    pub viewcone_gamma_degrees: f32,

    /// Authored view-cone length in metres.
    pub viewcone_length_metres: f32,
}

/// Loaded computer-map highlight marker snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputerHighlight {
    /// Script task id of the `ComputerHilight` task.
    pub task_id: i32,

    /// Whether the authored `Hilight` expression currently evaluates true.
    pub active: bool,

    /// Render-local marker position.
    pub position: WorldVector,

    /// Parsed task ids receiving computer-object marker events.
    pub target_task_ids: Vec<i32>,

    /// Authored map sprite selection token.
    pub click_sprite: String,

    /// Authored marker mesh resource token.
    pub marker_mesh: String,

    /// Authored marker color resource token.
    pub marker_color: String,

    /// Authored title localized text resource key.
    pub title_text_resource: String,

    /// Authored information localized text resource key.
    pub info_text_resource: String,
}

pub use igix_mission::TbaActivation;

/// Mission-level win/lose state produced by `LevelFlow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionFlowOutcome {
    /// Mission is still running.
    Running,

    /// Mission completed; next mission id follows the manifest chain.
    Completed {
        /// Manifest next mission id or `-1` sentinel.
        next_mission_id: i32,
    },

    /// Mission failed and the host should offer full retry.
    Failed,
}

/// Mission outcome and task transitions produced by one flow advance.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionFlowStep {
    /// Mission outcome after all flow tasks advanced.
    pub outcome: MissionFlowOutcome,

    /// State transitions emitted during this advance in task order.
    pub transitions: Vec<MissionFlowTransition>,
}

/// One state transition emitted by one mission-flow tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionFlowTransition {
    /// `LevelFlow` became complete.
    Completed {
        /// Manifest next mission id.
        next_mission_id: i32,
    },

    /// `LevelFlow` became failed.
    Failed,

    /// A cutscene finished its timeline.
    CutSceneFinished {
        /// Script task name of the cutscene task.
        script_name: String,
    },

    /// A conditional container changed enabled state.
    ContainerChanged {
        /// Script task name of the container task.
        script_name: String,

        /// Whether the container is enabled.
        enabled: bool,
    },

    /// An objective entry changed complete/failed state.
    ObjectiveChanged {
        /// Objective display label.
        label: String,

        /// Whether complete.
        complete: bool,

        /// Whether failed.
        failed: bool,
    },
}

/// One visible computer-objective slot state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowObjective {
    /// Objective field label from the mission script.
    pub label: String,

    /// Resolved mission task id from the authored `Link To Position` field.
    pub link_task_id: Option<i32>,

    /// Whether the objective condition is true.
    pub complete: bool,

    /// Whether the objective has failed.
    pub failed: bool,
}

/// One living human candidate tested by loaded `AreaActivate` volumes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaHuman {
    /// Render-local feet position in metres.
    pub position: WorldVector,

    /// Script team identifier used by `CRITERIA_HUMAN<n>` selectors.
    pub team: i32,
}

/// One active or completed status message for HUD display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowStatusMessage {
    /// Mission task id owning the message, used for send/sound tracking.
    pub task_id: i32,

    /// Loaded message text key, falling back to the task script name.
    pub label: String,

    /// Loaded sprite token from the task `Sprite` field.
    pub sprite: String,

    /// Loaded sound token from the task `Sound` field.
    pub sound: String,

    /// Whether the task marks this as a cutscene message.
    pub cutscene_message: bool,

    /// Whether the send condition has latched true.
    pub sent: bool,

    /// Tick when the message was first sent.
    pub sent_tick: u64,

    /// Whether the authored display duration has elapsed.
    pub finished_display: bool,

    /// Authored display duration in 30 Hz ticks.
    pub duration_ticks: u64,
}

/// One timer state for HUD display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowTimer {
    /// Script task name of the timer.
    pub label: String,

    /// Whether the timer is running.
    pub running: bool,

    /// Accumulated 30 Hz tick count.
    pub ticks: u64,
}

/// HUD-facing mission flow snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowHudState {
    /// Current mission outcome.
    pub outcome: MissionFlowOutcome,

    /// Global gameplay tick.
    pub tick: u64,

    /// Computer objective states.
    pub objectives: Vec<FlowObjective>,

    /// Status message states.
    pub messages: Vec<FlowStatusMessage>,

    /// Level timer states.
    pub timers: Vec<FlowTimer>,
}

/// Selected model stem for one state-bearing mission object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectModelSelection {
    /// Script task id of the object.
    pub task_id: i32,

    /// Index into the lossless mission raw-task list.
    pub raw_task_index: usize,

    /// Script task type name such as `Switch`.
    pub type_name: String,

    /// Selected model stem, or `None` when the object has no visible model.
    pub model: Option<String>,
}

/// Visual filter mode authored on one `EditCamera` keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutsceneFilterMode {
    /// No full-screen filter.
    None,

    /// Scanline and noise overlay.
    Line,

    /// Horizontal colour band overlay.
    Band,

    /// Animated horizontal colour band overlay.
    BandUpdate,

    /// Handheld-camera viewfinder overlay.
    Handicam,
}

impl CutsceneFilterMode {
    /// Parses one authored `CAMERAFILTER_TYPE_*` enum token.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim() {
            "CAMERAFILTER_TYPE_NONE" => Some(Self::None),
            "CAMERAFILTER_TYPE_LINE" => Some(Self::Line),
            "CAMERAFILTER_TYPE_BAND" => Some(Self::Band),
            "CAMERAFILTER_TYPE_BAND_UPDATE" => Some(Self::BandUpdate),
            "CAMERAFILTER_TYPE_HANDICAM" => Some(Self::Handicam),
            _ => None,
        }
    }
}

/// Authored RGB filter tint for one `EditCamera` keyframe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneFilterColor {
    /// Red component in the authored zero-to-one range.
    pub red: f64,

    /// Green component in the authored zero-to-one range.
    pub green: f64,

    /// Blue component in the authored zero-to-one range.
    pub blue: f64,
}

/// Authored cutscene camera noise and shake amplitudes at one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneCameraEffects {
    /// Active line/band filter strength from the authored `Noise` field.
    pub noise: f64,

    /// Active camera-shake strength from the authored `Camera shake` field.
    pub camera_shake: f64,
}

/// Interpolated cutscene camera pose in render-local engine space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneCameraPose {
    /// Render-local camera position in metres.
    pub position: WorldVector,

    /// Unit camera forward direction in render-local engine space.
    pub forward: WorldVector,

    /// Unit camera up direction in render-local engine space.
    pub up: WorldVector,

    /// Field-of-view multiplier relative to the baseline projection.
    pub fov_scale: f64,

    /// Effective viewport height factor after cutscene fade timing.
    pub viewport_height_factor: f64,

    /// Active noise and camera-shake amplitudes.
    pub effects: CutsceneCameraEffects,

    /// Active engine camera-filter mode number used by band overlay labels.
    pub filter_mode_number: i32,

    /// Cutscene playback time in seconds used by animated filters and shake.
    pub playback_seconds: f64,

    /// Interpolated cutscene time of day in hours.
    pub time_of_day: f64,

    /// Index of the active camera keyframe within its loaded timeline.
    pub camera_keyframe_index: usize,

    /// Active full-screen camera filter mode.
    pub filter_mode: CutsceneFilterMode,

    /// Active full-screen camera filter tint.
    pub filter_color: CutsceneFilterColor,
}

/// Script-driven absolute render-local pose for one mission object placement.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptedObjectPose {
    /// Raw mission task index owning the placement.
    pub raw_task_index: usize,

    /// Script task id of the object.
    pub task_id: i32,

    /// Render-local object placement position.
    pub position: WorldVector,

    /// Raw-axis Euler orientation angles in radians.
    pub orientation: OrientationAngles,
}

/// Script-driven visibility state for one manifest-style object task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectVisibility {
    /// Raw mission task index owning the object.
    pub raw_task_index: usize,

    /// Whether the object or overlay is currently visible or enabled.
    pub visible: bool,

    /// Canonical task type owning the visibility state.
    pub task_type: igix_mission::TaskType,
}

impl ObjectVisibility {
    /// Reports whether this visibility state belongs to the binocular overlay holder.
    #[must_use]
    pub fn is_binocular_overlay(&self) -> bool {
        self.task_type == igix_mission::TaskType::BinocularOverlayHolder
    }
}

/// Render-local elevator transform and floor state at one mission tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ElevatorPose {
    /// Script task id of the elevator.
    pub task_id: i32,

    /// Current raw path distance along the authored spline.
    pub track_position: f32,

    /// Active target floor index.
    pub target_floor: i32,

    /// Current settled floor index.
    pub current_floor: i32,

    /// Whether the elevator is moving.
    pub moving: bool,

    /// Render-local raw path position.
    pub position: WorldVector,

    /// Raw path orientation angles.
    pub orientation: OrientationAngles,
}

/// Render-local security camera pose and view-cone geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct ScameraPose {
    /// Script task id of the security camera.
    pub task_id: i32,

    /// Current engine-convention yaw in radians.
    pub yaw_radians: f32,

    /// Current lens pitch in radians.
    pub pitch_radians: f32,

    /// Half horizontal view-cone angle in radians.
    pub half_horizontal_radians: f32,

    /// Half vertical view-cone angle in radians.
    pub half_vertical_radians: f32,

    /// View-cone range in metres.
    pub range_metres: f32,

    /// Whether the camera is enabled and intact.
    pub active: bool,

    /// Whether the camera currently reports detection.
    pub detection: bool,

    /// Render-local camera pivot position.
    pub position: WorldVector,
}

/// One observable event emitted by native object task behavior.
#[derive(Debug, Clone, PartialEq)]
pub enum MissionObjectEvent {
    /// An elevator reached one target floor.
    ElevatorArrived {
        /// Script task id of the elevator.
        task_id: i32,

        /// Settled floor index.
        floor: i32,
    },

    /// An explodable object reached its detonated state.
    ExplodeObjectExploded {
        /// Script task id of the explodable object.
        task_id: i32,
    },

    /// An alarm-control task changed its active alarm state.
    AlarmChanged {
        /// Script task id of the alarm control.
        task_id: i32,

        /// Whether the alarm is now active.
        active: bool,
    },

    /// One object task requested playback of an authored sound sample.
    ObjectSound {
        /// Script task id owning the sound request.
        task_id: i32,

        /// Authored sound definition name.
        sound_name: String,

        /// Render-local playback position in metres.
        position: WorldVector,
    },

    /// A guard generator instantiated one template guard.
    GuardSpawned {
        /// Script task id of the owning generator.
        generator_task_id: i32,

        /// Raw task index of the template soldier.
        template_soldier_raw_index: usize,

        /// Raw task index of the template HumanAI task.
        template_ai_raw_index: usize,

        /// Script task id selecting the template AI script.
        template_ai_task_id: i32,

        /// Monotonic generator-local spawn instance identifier.
        instance_id: u64,
    },
}
