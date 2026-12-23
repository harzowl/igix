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

/// Mission-flow vehicle, container, cutscene and camera-filter subsystem state.
#[derive(Debug)]
pub struct MissionFlowSubsystems {
    /// Optional render-local player listener position for ambient sound areas.
    pub(in crate::flow) ambient_listener: Option<WorldVector>,

    /// Vehicle candidates supplied for `AreaActivate` counting.
    pub(in crate::flow) area_vehicles: Vec<WorldVector>,

    /// Current raw task positions used by cutscene link and look-at references.
    pub(in crate::flow) task_positions: HashMap<i32, RawPosition>,

    /// Initial raw task positions used to follow moving link references.
    pub(in crate::flow) task_initial_positions: HashMap<i32, RawPosition>,

    /// Current engine-space task rotations used to follow linked cutscene tasks.
    pub(in crate::flow) task_rotations: HashMap<i32, TaskRotation>,

    /// Initial engine-space task rotations stored when cutscene links resolve.
    pub(in crate::flow) task_initial_rotations: HashMap<i32, TaskRotation>,

    /// Raw mission tasks gated by one or more ancestor conditional containers.
    pub(in crate::flow) container_members: Vec<ContainerMember>,

    /// Whether a scripted cutscene is actively playing this tick.
    pub(in crate::flow) cutscene_active: bool,

    /// Active interpolated cutscene camera pose for host rendering.
    pub(in crate::flow) cutscene_pose: Option<crate::flow::types::CutsceneCameraPose>,

    /// Engine camera-filter mode number cycled by `BAND_UPDATE` keyframes.
    pub(in crate::flow) camera_filter_mode: i32,
}
