//! Mission-flow outcome and HUD state types.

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

    /// Whether the objective condition is true.
    pub complete: bool,

    /// Whether the objective has failed.
    pub failed: bool,
}

/// One active or completed status message for HUD display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowStatusMessage {
    /// Script message field or task name used as text key.
    pub label: String,

    /// Whether the send condition has latched true.
    pub sent: bool,

    /// Tick when the message was first sent.
    pub sent_tick: u64,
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
