//! Mission-flow runtime execution and subsystem field records.

use std::collections::HashMap;

use igix_core::RawPosition;

use crate::flow::cutscene_pose::TaskRotation;
use crate::flow::state::ContainerMember;
use crate::flow::state::FlowTask;
use crate::flow::types::{
    AreaHuman, FlowObjective, FlowStatusMessage, FlowTimer, MissionObjectEvent,
};
use crate::player::WorldVector;

/// Mission-flow tasks, clock, messages, timers, objectives and queued events.
#[derive(Debug)]
pub struct MissionFlowExecution {
    /// Supported flow tasks in mission task order.
    pub(in crate::flow) tasks: Vec<FlowTask>,

    /// Current gameplay tick derived from elapsed mission time.
    pub(in crate::flow) tick: u64,

    /// Continuous elapsed mission time in seconds.
    pub(in crate::flow) time_seconds: f64,

    /// Last observed status-message clear serial.
    pub(in crate::flow) last_clear_serial: u64,

    /// Tick cutoff for clearing previously sent status messages.
    pub(in crate::flow) message_clear_tick: Option<u64>,

    /// Computer objectives for HUD.
    pub(in crate::flow) objectives: Vec<FlowObjective>,

    /// Status messages for HUD.
    pub(in crate::flow) messages: Vec<FlowStatusMessage>,

    /// Level timers for HUD.
    pub(in crate::flow) timers: Vec<FlowTimer>,

    /// Optional render-local player observer used by security camera cones.
    pub(in crate::flow) scamera_observer: Option<WorldVector>,

    /// Native object events emitted during the latest advance calls.
    pub(in crate::flow) object_events: Vec<MissionObjectEvent>,

    /// Effect simulation events emitted during the latest advance calls.
    pub(in crate::flow) effect_events: Vec<crate::flow::types::MissionEffectEvent>,

    /// Living human candidates supplied for `AreaActivate` counting.
    pub(in crate::flow) area_humans: Vec<AreaHuman>,
}

/// Script task-id-keyed pose tables.
#[derive(Debug, Default)]
pub struct TaskPoseTables {
    /// Current raw task positions keyed by script task id.
    pub(in crate::flow) positions: HashMap<i32, RawPosition>,

    /// Initial raw task positions keyed by script task id.
    pub(in crate::flow) initial_positions: HashMap<i32, RawPosition>,

    /// Current engine-space task rotations keyed by script task id.
    pub(in crate::flow) rotations: HashMap<i32, TaskRotation>,

    /// Initial engine-space task rotations keyed by script task id.
    pub(in crate::flow) initial_rotations: HashMap<i32, TaskRotation>,
}

/// Raw mission-index-keyed pose tables for owner attachment composition.
#[derive(Debug, Default)]
pub struct RawTaskPoseTables {
    /// Current raw task positions keyed by raw mission task index.
    pub(in crate::flow) positions: HashMap<usize, RawPosition>,

    /// Initial raw task positions keyed by raw mission task index.
    pub(in crate::flow) initial_positions: HashMap<usize, RawPosition>,

    /// Current engine-space rotations keyed by raw mission task index.
    pub(in crate::flow) rotations: HashMap<usize, TaskRotation>,

    /// Initial engine-space rotations keyed by raw mission task index.
    pub(in crate::flow) initial_rotations: HashMap<usize, TaskRotation>,
}

/// Bidirectional script task id and raw mission task index lookup tables.
#[derive(Debug, Default)]
pub struct TaskIndexTables {
    /// Script task id for each raw mission task index when non-negative.
    pub(in crate::flow) raw_to_task_id: HashMap<usize, i32>,

    /// First raw mission task index for each non-negative script task id.
    pub(in crate::flow) task_to_raw: HashMap<i32, usize>,
}

/// Mission-flow vehicle, container, cutscene and camera-filter subsystem state.
#[derive(Debug)]
pub struct MissionFlowSubsystems {
    /// Optional render-local player listener position for ambient sound areas.
    pub(in crate::flow) ambient_listener: Option<WorldVector>,

    /// Vehicle candidates supplied for `AreaActivate` counting.
    pub(in crate::flow) area_vehicles: Vec<WorldVector>,

    /// Script task-id-keyed current and initial pose tables.
    pub(in crate::flow) task_poses: TaskPoseTables,

    /// Raw-index-keyed current and initial pose tables.
    pub(in crate::flow) raw_task_poses: RawTaskPoseTables,

    /// Script task id and raw mission task index lookups.
    pub(in crate::flow) task_index: TaskIndexTables,

    /// Nearest object-base owner raw task index for each raw mission task.
    pub(in crate::flow) object_parent_by_raw: Vec<Option<usize>>,

    /// Raw mission tasks gated by one or more ancestor conditional containers.
    pub(in crate::flow) container_members: Vec<ContainerMember>,

    /// Whether a scripted cutscene is actively playing this tick.
    pub(in crate::flow) cutscene_active: bool,

    /// Active interpolated cutscene camera pose for host rendering.
    pub(in crate::flow) cutscene_pose: Option<crate::flow::types::CutsceneCameraPose>,

    /// Engine camera-filter mode number cycled by `BAND_UPDATE` keyframes.
    pub(in crate::flow) camera_filter_mode: i32,
}
