//! Authored AI agent component state records.

use crate::player::WorldVector;

/// AI agent patrol nodes, path steps and cursors.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentPatrol {
    /// Patrol node sequence from task data.
    #[builder(skip = Vec::new())]
    pub patrol_nodes: Vec<i32>,

    /// Next patrol node cursor.
    #[builder(skip = 0)]
    pub patrol_index: usize,

    /// Authored patrol path steps owned by the current patrol action.
    #[builder(skip = Vec::new())]
    pub patrol_path: Vec<crate::systems::NavigationPatrolStep>,

    /// Cursor of the current patrol step in `patrol_path`.
    #[builder(skip = 0)]
    pub patrol_path_index: usize,

    /// Remaining authored delay ticks on the current patrol step.
    #[builder(skip = 0)]
    pub patrol_wait_ticks: i32,

    /// Whether an authored crouch command selected crouched patrol state.
    #[builder(skip = false)]
    pub patrol_crouched: bool,
}

impl Default for AiAgentPatrol {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent pending activation target and task id.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentActivation {
    /// Script task id waiting for the agent to arrive and activate.
    #[builder(skip = None)]
    pub activation_task_id: Option<i32>,

    /// Render-local position of the pending activation target.
    #[builder(skip = None)]
    pub activation_position: Option<WorldVector>,
}

impl Default for AiAgentActivation {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent scripted fire aim ticks and target state.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentFire {
    /// Remaining scripted fire aim ticks.
    #[builder(skip = 0)]
    pub fire_aim_ticks: i32,

    /// Scripted fire target graph node when one was supplied.
    #[builder(skip = None)]
    pub fire_target_node: Option<i32>,

    /// Render-local position of the active scripted fire target.
    #[builder(skip = None)]
    pub fire_target_position: Option<WorldVector>,
}

impl Default for AiAgentFire {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent active navigation route nodes and cursor.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentPath {
    /// Remaining dense node ids along the active navigation route.
    #[builder(skip = Vec::new())]
    pub path_nodes: Vec<i32>,

    /// Cursor of the next node in `path_nodes`.
    #[builder(skip = 0)]
    pub path_index: usize,
}

impl Default for AiAgentPath {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent script-driven invulnerability and instant-death flags.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentScript {
    /// Named sound actions queued by recent AI scripts for host playback.
    #[builder(skip = Vec::new())]
    pub pending_sounds: Vec<AiSoundAction>,

    /// Raw script-controlled invulnerability setting; positive prevents damage.
    #[builder(skip = 0)]
    pub script_invulnerability: i32,

    /// Whether positive damage triggers an immediate scripted kill.
    #[builder(skip = false)]
    pub script_instant_death: bool,

    /// Full primary and secondary authored view cones when initialized from mission data.
    #[builder(skip = None)]
    pub perception_views: Option<crate::systems::ai_types::AiPerceptionViews>,

    /// Whether an active mission alarm state selected the alarm cone ranges.
    #[builder(skip = false)]
    pub alarm_active: bool,
}

impl Default for AiAgentScript {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent scripted animation clip state.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentAnimation {
    /// Last animation clip requested by a recovered AI action, or `-1`.
    #[builder(skip = -1)]
    pub clip_id: i32,

    /// Seconds elapsed since the current scripted animation clip started.
    #[builder(skip = 0.0)]
    pub elapsed_seconds: f32,
}

impl Default for AiAgentAnimation {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// One named sound request queued by an AI script `AIAction_PlaySound`.
#[derive(Debug, Clone, PartialEq)]
pub struct AiSoundAction {
    /// Authored sound definition name.
    pub sound: String,

    /// Whether the action requested the global/non-spatial playback path.
    pub global: bool,

    /// Agent position in metres when the sound action was queued.
    pub position: WorldVector,
}

/// AI agent identity, readiness, animation, route and health state.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
#[builder(start_fn = new)]
pub struct AiAgentCore {
    /// Stable agent id.
    #[builder(start_fn)]
    pub id: i32,

    /// Team id used for friendly/enemy filtering.
    #[builder(start_fn)]
    pub team: i32,

    /// Forward facing yaw in degrees.
    #[builder(start_fn)]
    pub yaw_degrees: f64,

    /// Last tick when the agent fired or engaged.
    #[builder(skip = 0)]
    pub last_engage_tick: u64,

    /// Whether the agent may dispatch a weapon shot now.
    #[builder(skip = false)]
    pub ready_to_fire: bool,

    /// Scripted animation clip id and elapsed clip-local time.
    #[builder(skip = AiAgentAnimation::default())]
    pub animation: AiAgentAnimation,

    /// Authored HumanAI script task id when paired with mission data. Defaults to `-1`.
    #[builder(default = -1)]
    pub ai_task_id: i32,

    /// Optional movement destination supplied by a script action.
    #[builder(skip = None)]
    pub destination: Option<WorldVector>,

    /// Stationary-gun task id currently occupied by the agent.
    #[builder(skip = None)]
    pub gunner_task_id: Option<i32>,

    /// Authored navigation graph identifier bound to this agent, or `-1`. Defaults to `-1`.
    #[builder(default = -1)]
    pub graph_id: i32,

    /// Whether the active route uses the scripted run mode.
    #[builder(skip = false)]
    pub move_run: bool,

    /// Current normalized actor health in `0..=max_health`.
    #[builder(skip = 1.0)]
    pub health: f32,
}

/// AI agent maximum health and death animation selection.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentVitals {
    /// Maximum normalized actor health from the human actor scale.
    #[builder(skip = 1.0)]
    pub max_health: f32,

    /// Script-configured death animation clip id, or `-1`.
    #[builder(skip = -1)]
    pub death_animation_id: i32,
}

impl Default for AiAgentVitals {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// AI agent hostile target and owning soldier task references.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgentTarget {
    /// Current hostile target id.
    #[builder(skip = None)]
    pub target_id: Option<i32>,

    /// Last known target world position for combat timeout and evasive cover.
    #[builder(skip = None)]
    pub target_position: Option<WorldVector>,

    /// Authored owner soldier task id when paired with mission data. Defaults to `-1`.
    #[builder(default = -1)]
    pub soldier_task_id: i32,

    /// Raw mission task index of the authored soldier placement when paired.
    /// Defaults to `None`.
    pub soldier_raw_task_index: Option<usize>,
}

impl Default for AiAgentTarget {
    fn default() -> Self {
        Self::builder().build()
    }
}
